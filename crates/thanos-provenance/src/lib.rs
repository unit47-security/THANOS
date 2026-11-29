//! Byte-level observed write attribution with bounded retained history.
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};
use thanos_core::*;
use thanos_trace::Trace;
pub const DEFAULT_HISTORY: usize = 1024;
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Write {
    pub event: u64,
    pub thread: u64,
    pub address: u64,
    pub bytes: Vec<u8>,
}
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct History {
    pub writes: Vec<Write>,
    pub truncated: bool,
    pub capacity: usize,
}
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Origin {
    pub address: u64,
    pub observed: u8,
    pub write_event: Option<u64>,
    pub evidence: String,
}
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Provenance {
    pub event: u64,
    pub origins: Vec<Origin>,
    pub causal_inference: bool,
    pub history_truncated: bool,
}
pub fn history(trace: &Trace, address: u64, capacity: usize) -> Result<History> {
    trace.validate()?;
    addresses(address, 1, trace.payload.metadata.address_bits)?;
    if capacity == 0 || capacity > MAX_EVENTS {
        return Err(invalid("invalid history capacity"));
    }
    let mut writes = VecDeque::new();
    let mut truncated = false;
    for e in &trace.payload.events {
        if let EventKind::Write {
            address: a, bytes, ..
        } = &e.kind
        {
            if addresses(*a, bytes.len(), trace.payload.metadata.address_bits)?.contains(&address) {
                if writes.len() == capacity {
                    writes.pop_front();
                    truncated = true;
                }
                writes.push_back(Write {
                    event: e.id,
                    thread: e.thread,
                    address: *a,
                    bytes: bytes.clone(),
                });
            }
        }
    }
    Ok(History {
        writes: writes.into(),
        truncated,
        capacity,
    })
}
pub fn provenance(trace: &Trace, event: u64, capacity: usize) -> Result<Provenance> {
    trace.validate()?;
    if capacity == 0 || capacity > MAX_EVENTS {
        return Err(invalid("invalid history capacity"));
    }
    let read = trace
        .payload
        .events
        .iter()
        .find(|e| e.id == event)
        .ok_or_else(|| invalid("event does not exist"))?;
    let EventKind::Read { address, bytes } = &read.kind else {
        return Err(invalid("provenance requires a read event"));
    };
    let mut origins: BTreeMap<u64, (u64, u8)> = BTreeMap::new();
    let mut retained: VecDeque<(u64, Vec<u64>)> = VecDeque::new();
    let mut truncated = false;
    for e in trace.payload.events.iter().take_while(|e| e.id < event) {
        match &e.kind {
            EventKind::Write { address, bytes, .. } => {
                let addrs: Vec<_> =
                    addresses(*address, bytes.len(), trace.payload.metadata.address_bits)?
                        .collect();
                for (a, b) in addrs.iter().zip(bytes) {
                    origins.insert(*a, (e.id, *b));
                }
                retained.push_back((e.id, addrs));
                if retained.len() > capacity {
                    let (old, addrs) = retained.pop_front().expect("nonempty history");
                    truncated = true;
                    for a in addrs {
                        if origins.get(&a).is_some_and(|(id, _)| *id == old) {
                            origins.remove(&a);
                        }
                    }
                }
            }
            EventKind::Read { address, bytes } => {
                for (a, b) in addresses(*address, bytes.len(), trace.payload.metadata.address_bits)?
                    .zip(bytes)
                {
                    if origins.get(&a).is_some_and(|(_, v)| v != b) {
                        origins.remove(&a);
                    }
                }
            }
            EventKind::Gap { address, length } => {
                for a in addresses(
                    *address,
                    *length as usize,
                    trace.payload.metadata.address_bits,
                )? {
                    origins.remove(&a);
                }
            }
            _ => {}
        }
    }
    let origins = addresses(*address, bytes.len(), trace.payload.metadata.address_bits)?
        .zip(bytes)
        .map(|(a, b)| {
            let (write_event, evidence) = match origins.get(&a) {
                Some((id, v)) if v == b => (Some(*id), "observed_write_in_recorded_order"),
                Some(_) => (None, "conflicting_observation"),
                None => (None, "unknown_or_missing_evidence"),
            };
            Origin {
                address: a,
                observed: *b,
                write_event,
                evidence: evidence.into(),
            }
        })
        .collect();
    Ok(Provenance {
        event,
        origins,
        causal_inference: false,
        history_truncated: truncated,
    })
}

pub mod v2;
