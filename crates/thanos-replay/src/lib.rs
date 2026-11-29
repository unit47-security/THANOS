//! Forward application of explicit synthetic events, not CPU emulation.
use serde::Serialize;
use std::collections::BTreeMap;
use thanos_core::*;
use thanos_trace::Trace;
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Replay {
    pub last_event: Option<u64>,
    pub state: State,
    pub unknown_observations: usize,
}
fn divergence(
    event: u64,
    subject: String,
    expected: impl std::fmt::Debug,
    actual: impl std::fmt::Debug,
) -> Error {
    Error::Divergence {
        event,
        subject,
        expected: format!("{expected:?}"),
        actual: format!("{actual:?}"),
    }
}
pub fn replay(trace: &Trace, until: Option<u64>) -> Result<Replay> {
    trace.validate()?;
    if until.is_some_and(|id| !trace.payload.events.iter().any(|e| e.id == id)) {
        return Err(invalid("selected event does not exist"));
    }
    let mut r = Replay {
        last_event: None,
        state: State::default(),
        unknown_observations: 0,
    };
    let mut checkpoints: BTreeMap<u64, Vec<&Checkpoint>> = BTreeMap::new();
    for c in &trace.payload.checkpoints {
        checkpoints.entry(c.after_event).or_default().push(c);
    }
    if let Some(initial) = checkpoints.get(&0).and_then(|c| c.first()) {
        r.state = initial.state.clone();
    }
    for e in &trace.payload.events {
        if until.is_some_and(|id| e.id > id) {
            break;
        }
        match &e.kind {
            EventKind::Instruction { .. } => {}
            EventKind::Register {
                name,
                before,
                after,
            } => {
                let regs = r.state.registers.entry(e.thread).or_default();
                if let Some(expected) = before {
                    match regs.get(name) {
                        Some(actual) if actual != expected => {
                            return Err(divergence(
                                e.id,
                                format!("register {name}"),
                                expected,
                                actual,
                            ))
                        }
                        None => r.unknown_observations += 1,
                        _ => {}
                    }
                }
                regs.insert(name.clone(), *after);
            }
            EventKind::Read { address, bytes }
            | EventKind::Write {
                address,
                before: Some(bytes),
                ..
            } => {
                for (a, expected) in
                    addresses(*address, bytes.len(), trace.payload.metadata.address_bits)?
                        .zip(bytes)
                {
                    match r.state.memory.get(&a) {
                        Some(actual) if actual != expected => {
                            return Err(divergence(
                                e.id,
                                format!("memory {a:#x}"),
                                expected,
                                actual,
                            ))
                        }
                        None => r.unknown_observations += 1,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        match &e.kind {
            EventKind::Write { address, bytes, .. } => {
                for (a, b) in addresses(*address, bytes.len(), trace.payload.metadata.address_bits)?
                    .zip(bytes)
                {
                    r.state.memory.insert(a, *b);
                }
                if r.state.memory.len() > MAX_MODELED_BYTES {
                    return Err(invalid("modeled memory limit exceeded"));
                }
            }
            EventKind::Gap { address, length } => {
                for a in addresses(
                    *address,
                    *length as usize,
                    trace.payload.metadata.address_bits,
                )? {
                    r.state.memory.remove(&a);
                }
            }
            _ => {}
        }
        for c in checkpoints.get(&e.id).into_iter().flatten() {
            if c.state != r.state {
                return Err(divergence(
                    e.id,
                    format!("checkpoint {}", c.id),
                    &c.state,
                    &r.state,
                ));
            }
        }
        r.last_event = Some(e.id);
    }
    Ok(r)
}

pub mod v2;
