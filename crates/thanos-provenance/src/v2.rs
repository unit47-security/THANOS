//! Scoped range queries; evidence reasons remain byte-specific and conservative.
use serde::Serialize;
use std::collections::VecDeque;
use thanos_core::v2::*;
use thanos_core::{addresses, invalid, Result, MAX_EVENTS};
use thanos_trace::v2::{overlaps, range, Trace};
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Origin {
    pub address: u64,
    pub observed: u8,
    pub write_event: Option<u64>,
    pub candidate_write_event: Option<u64>,
    pub writer_process: Option<u64>,
    pub writer_thread: Option<u64>,
    pub evidence: String,
}
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Provenance {
    pub event: u64,
    pub process: u64,
    pub address_space: u64,
    pub origins: Vec<Origin>,
    pub causal_inference: bool,
    pub history_truncated: bool,
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Entry {
    pub event: u64,
    pub process: u64,
    pub thread: u64,
    pub address: u64,
    pub length: u64,
    pub evidence: String,
    pub bytes: Option<Vec<u8>>,
}
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct History {
    pub address_space: u64,
    pub address: u64,
    pub length: usize,
    pub entries: Vec<Entry>,
    pub capacity: usize,
    pub truncated: bool,
}
fn capacity(n: usize) -> Result<()> {
    if n == 0 || n > MAX_EVENTS {
        return Err(invalid("invalid history capacity"));
    }
    Ok(())
}
pub fn history(
    trace: &Trace,
    space: u64,
    address: u64,
    length: usize,
    limit: usize,
) -> Result<History> {
    trace.validate()?;
    capacity(limit)?;
    addresses(address, length, trace.payload.metadata.address_bits)?;
    if !trace.payload.address_spaces.contains(&space) {
        return Err(invalid("unknown address space"));
    }
    let query = range(address, length as u64, trace.payload.metadata.address_bits)?;
    let mut entries = VecDeque::new();
    let mut truncated = false;
    for e in trace
        .payload
        .events
        .iter()
        .filter(|e| e.address_space == space)
    {
        let (a, len, reason, bytes) = match &e.kind {
            EventKind::Write { address, bytes, .. } => (
                *address,
                bytes.len() as u64,
                "observed_write",
                Some(bytes.clone()),
            ),
            EventKind::Gap { address, length } => {
                (*address, *length as u64, "missing_write_evidence", None)
            }
            EventKind::Unmap { address, length } => {
                (*address, *length, "unmap_invalidates_origin", None)
            }
            EventKind::Map { mapping } => (
                mapping.address,
                mapping.length,
                "map_starts_unknown_lifetime",
                None,
            ),
            _ => continue,
        };
        if overlaps(query, range(a, len, trace.payload.metadata.address_bits)?) {
            if entries.len() == limit {
                entries.pop_front();
                truncated = true;
            }
            entries.push_back(Entry {
                event: e.id,
                process: e.process,
                thread: e.thread,
                address: a,
                length: len,
                evidence: reason.into(),
                bytes,
            });
        }
    }
    Ok(History {
        address_space: space,
        address,
        length,
        entries: entries.into(),
        capacity: limit,
        truncated,
    })
}
#[derive(Clone)]
struct Known {
    event: u64,
    process: u64,
    thread: u64,
    value: u8,
}
#[derive(Clone)]
struct Byte {
    known: Option<Known>,
    reason: &'static str,
}
pub fn provenance(trace: &Trace, event: u64, limit: usize) -> Result<Provenance> {
    trace.validate()?;
    capacity(limit)?;
    let read = trace
        .payload
        .events
        .iter()
        .find(|e| e.id == event)
        .ok_or_else(|| invalid("event does not exist"))?;
    let EventKind::Read { address, bytes } = &read.kind else {
        return Err(invalid("provenance requires a read event"));
    };
    let query = range(
        *address,
        bytes.len() as u64,
        trace.payload.metadata.address_bits,
    )?;
    let mut state = vec![
        Byte {
            known: None,
            reason: "not_recorded"
        };
        bytes.len()
    ];
    if let Some(c) = trace
        .payload
        .checkpoints
        .iter()
        .find(|c| c.after_event == 0)
    {
        for (i, b) in state.iter_mut().enumerate() {
            if c.state
                .memory
                .get(&read.address_space)
                .is_some_and(|m| m.contains_key(&(*address + i as u64)))
            {
                b.reason = "checkpoint_without_write_origin";
            }
        }
    }
    let mut writes = VecDeque::new();
    let mut truncated = false;
    for e in trace.payload.events.iter().take_while(|e| e.id < event) {
        if matches!(e.kind, EventKind::Write { .. }) {
            writes.push_back(e.id);
            if writes.len() > limit {
                let old = writes.pop_front().expect("nonempty writes");
                truncated = true;
                for b in &mut state {
                    if b.known.as_ref().is_some_and(|k| k.event == old) {
                        b.known = None;
                        b.reason = "history_evicted";
                    }
                }
            }
        }
        if e.address_space != read.address_space {
            continue;
        }
        let (a, len, reason, data) = match &e.kind {
            EventKind::Write { address, bytes, .. } => {
                (*address, bytes.len() as u64, "observed_write", Some(bytes))
            }
            EventKind::Read { address, bytes } => (
                *address,
                bytes.len() as u64,
                "prior_conflicting_observation",
                Some(bytes),
            ),
            EventKind::Gap { address, length } => {
                (*address, *length as u64, "missing_write_evidence", None)
            }
            EventKind::Map { mapping } => (
                mapping.address,
                mapping.length,
                "new_mapping_without_write_origin",
                None,
            ),
            EventKind::Unmap { address, length } => (*address, *length, "unmapped", None),
            _ => continue,
        };
        let r = range(a, len, trace.payload.metadata.address_bits)?;
        if !overlaps(query, r) {
            continue;
        }
        for q in query.0.max(r.0)..=query.1.min(r.1) {
            let b = &mut state[(q - query.0) as usize];
            if matches!(e.kind, EventKind::Write { .. }) {
                b.known = Some(Known {
                    event: e.id,
                    process: e.process,
                    thread: e.thread,
                    value: data.expect("write data")[(q - a) as usize],
                });
                b.reason = "observed_write";
            } else if matches!(e.kind, EventKind::Read { .. }) {
                if b.known
                    .as_ref()
                    .is_some_and(|k| k.value != data.expect("read data")[(q - a) as usize])
                {
                    b.known = None;
                    b.reason = reason;
                }
            } else {
                b.known = None;
                b.reason = reason;
            }
        }
    }
    let complete = trace.payload.metadata.memory_coverage == Coverage::Complete;
    let origins = state
        .into_iter()
        .zip(bytes)
        .enumerate()
        .map(|(i, (b, observed))| {
            let mut o = Origin {
                address: *address + i as u64,
                observed: *observed,
                write_event: None,
                candidate_write_event: None,
                writer_process: None,
                writer_thread: None,
                evidence: b.reason.into(),
            };
            if let Some(k) = b.known {
                if k.value != *observed {
                    o.evidence = "conflicting_observation".into();
                } else {
                    o.writer_process = Some(k.process);
                    o.writer_thread = Some(k.thread);
                    if complete {
                        o.write_event = Some(k.event);
                        o.evidence = "observed_write_in_declared_complete_order".into();
                    } else {
                        o.candidate_write_event = Some(k.event);
                        o.evidence = "candidate_only_sampled_coverage".into();
                    }
                }
            }
            o
        })
        .collect();
    Ok(Provenance {
        event,
        process: read.process,
        address_space: read.address_space,
        origins,
        causal_inference: false,
        history_truncated: truncated,
    })
}
