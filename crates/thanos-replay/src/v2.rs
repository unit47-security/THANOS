//! Verified checkpoint navigation for scoped modeled traces.
use serde::Serialize;
use std::collections::BTreeMap;
use thanos_core::v2::*;
use thanos_core::{addresses, invalid, Result, MAX_MODELED_BYTES};
use thanos_trace::v2::{overlaps, range, Trace, MAX_MAPPINGS, MAX_REGISTERS};
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Replay {
    pub last_event: Option<u64>,
    pub state: State,
    pub unknown_observations: usize,
    pub checkpoint_used: Option<u64>,
    pub applied_events: usize,
}
#[derive(Clone)]
struct Machine {
    state: State,
    unknown: usize,
    bytes: usize,
    registers: usize,
    maps: usize,
}
impl Machine {
    fn new(state: State) -> Self {
        let bytes = state.memory.values().map(|m| m.len()).sum();
        let registers = state
            .registers
            .values()
            .flat_map(|t| t.values())
            .map(|r| r.len())
            .sum();
        let maps = state.mappings.values().map(Vec::len).sum();
        Self {
            state,
            unknown: 0,
            bytes,
            registers,
            maps,
        }
    }
    fn mapped(
        &self,
        e: &Event,
        address: u64,
        length: usize,
        bits: u8,
        permission: char,
    ) -> Result<()> {
        let r = range(address, length as u64, bits)?;
        if !self
            .state
            .mappings
            .get(&e.address_space)
            .is_some_and(|maps| {
                maps.iter().any(|m| {
                    r.0 >= m.address
                        && r.1 - m.address < m.length
                        && match permission {
                            'r' => m.read,
                            'w' => m.write,
                            'x' => m.execute,
                            _ => true,
                        }
                })
            })
        {
            return Err(invalid(format!(
                "event {}: unmapped range or missing permission in space {}",
                e.id, e.address_space
            )));
        }
        Ok(())
    }
    fn expected(&mut self, e: &Event, address: u64, bytes: &[u8], bits: u8) -> Result<()> {
        for (a, b) in addresses(address, bytes.len(), bits)?.zip(bytes) {
            match self
                .state
                .memory
                .get(&e.address_space)
                .and_then(|m| m.get(&a))
            {
                Some(actual) if actual != b => {
                    return Err(super::divergence(
                        e.id,
                        format!("space {} memory {a:#x}", e.address_space),
                        b,
                        actual,
                    ))
                }
                None => self.unknown += 1,
                _ => {}
            }
        }
        Ok(())
    }
    fn apply(&mut self, e: &Event, bits: u8) -> Result<()> {
        match &e.kind {
            EventKind::Instruction { address, bytes } => {
                self.mapped(e, *address, bytes.len(), bits, 'x')?;
            }
            EventKind::Register {
                name,
                before,
                after,
            } => {
                let regs = self
                    .state
                    .registers
                    .entry(e.process)
                    .or_default()
                    .entry(e.thread)
                    .or_default();
                if let Some(expected) = before {
                    match regs.get(name) {
                        Some(actual) if actual != expected => {
                            return Err(super::divergence(
                                e.id,
                                format!(
                                    "process {} thread {} register {name}",
                                    e.process, e.thread
                                ),
                                expected,
                                actual,
                            ))
                        }
                        None => self.unknown += 1,
                        _ => {}
                    }
                }
                if !regs.contains_key(name) {
                    self.registers += 1;
                    if self.registers > MAX_REGISTERS {
                        return Err(invalid("register limit exceeded"));
                    }
                }
                regs.insert(name.clone(), *after);
            }
            EventKind::Read { address, bytes } => {
                self.mapped(e, *address, bytes.len(), bits, 'r')?;
                self.expected(e, *address, bytes, bits)?;
            }
            EventKind::Write {
                address,
                before,
                bytes,
            } => {
                self.mapped(e, *address, bytes.len(), bits, 'w')?;
                if let Some(b) = before {
                    self.expected(e, *address, b, bits)?;
                }
                let mem = self.state.memory.entry(e.address_space).or_default();
                for (a, b) in addresses(*address, bytes.len(), bits)?.zip(bytes) {
                    if mem.insert(a, *b).is_none() {
                        self.bytes += 1;
                    }
                }
                if self.bytes > MAX_MODELED_BYTES {
                    return Err(invalid("modeled memory limit exceeded"));
                }
            }
            EventKind::Gap { address, length } => {
                self.mapped(e, *address, *length as usize, bits, '?')?;
                if let Some(mem) = self.state.memory.get_mut(&e.address_space) {
                    for a in addresses(*address, *length as usize, bits)? {
                        if mem.remove(&a).is_some() {
                            self.bytes -= 1;
                        }
                    }
                }
                self.prune_memory(e.address_space);
            }
            EventKind::Map { mapping } => {
                let new = range(mapping.address, mapping.length, bits)?;
                let maps = self.state.mappings.entry(e.address_space).or_default();
                if maps
                    .iter()
                    .any(|m| overlaps(new, (m.address, m.address + (m.length - 1))))
                {
                    return Err(invalid(format!("event {}: overlapping map", e.id)));
                }
                self.maps += 1;
                if self.maps > MAX_MAPPINGS {
                    return Err(invalid("mapping limit exceeded"));
                }
                maps.push(mapping.clone());
                maps.sort_by_key(|m| m.address);
            }
            EventKind::Unmap { address, length } => {
                let r = range(*address, *length, bits)?;
                let maps = self
                    .state
                    .mappings
                    .get_mut(&e.address_space)
                    .ok_or_else(|| invalid(format!("event {}: unmap without mapping", e.id)))?;
                let i = maps
                    .iter()
                    .position(|m| r.0 >= m.address && r.1 - m.address < m.length)
                    .ok_or_else(|| {
                        invalid(format!(
                            "event {}: unmap must be contained in one mapping",
                            e.id
                        ))
                    })?;
                let old = maps.remove(i);
                self.maps -= 1;
                let end = old.address + (old.length - 1);
                if old.address < r.0 {
                    let mut left = old.clone();
                    left.length = r.0 - old.address;
                    maps.push(left);
                    self.maps += 1;
                }
                if r.1 < end {
                    let mut right = old;
                    right.address = r.1 + 1;
                    right.length = end - r.1;
                    maps.push(right);
                    self.maps += 1;
                }
                if self.maps > MAX_MAPPINGS {
                    return Err(invalid("mapping limit exceeded"));
                }
                maps.sort_by_key(|m| m.address);
                if maps.is_empty() {
                    self.state.mappings.remove(&e.address_space);
                }
                if let Some(mem) = self.state.memory.get_mut(&e.address_space) {
                    let before = mem.len();
                    mem.retain(|a, _| *a < r.0 || *a > r.1);
                    self.bytes -= before - mem.len();
                }
                self.prune_memory(e.address_space);
            }
        }
        Ok(())
    }
    fn prune_memory(&mut self, space: u64) {
        if self.state.memory.get(&space).is_some_and(|m| m.is_empty()) {
            self.state.memory.remove(&space);
        }
    }
}
/// A session fully verifies the supplied trace before allowing checkpoint-based seeks.
/// Thus seeking past a bad prefix cannot hide its divergence.
pub struct Session<'a> {
    trace: &'a Trace,
    checkpoints: BTreeMap<u64, (usize, Machine)>,
    current: Option<u64>,
}
impl<'a> Session<'a> {
    pub fn new(trace: &'a Trace) -> Result<Self> {
        trace.validate()?;
        let initial = trace
            .payload
            .checkpoints
            .iter()
            .find(|c| c.after_event == 0)
            .map(|c| c.state.clone())
            .unwrap_or_default();
        let mut machine = Machine::new(initial);
        let mut checkpoints = BTreeMap::new();
        checkpoints.insert(0, (0, machine.clone()));
        let mut assertions: BTreeMap<u64, Vec<&Checkpoint>> = BTreeMap::new();
        for c in trace
            .payload
            .checkpoints
            .iter()
            .filter(|c| c.after_event != 0)
        {
            assertions.entry(c.after_event).or_default().push(c);
        }
        for (i, e) in trace.payload.events.iter().enumerate() {
            machine.apply(e, trace.payload.metadata.address_bits)?;
            if let Some(cs) = assertions.get(&e.id) {
                for c in cs {
                    if c.state != machine.state {
                        return Err(super::divergence(
                            e.id,
                            format!("checkpoint {}", c.id),
                            &c.state,
                            &machine.state,
                        ));
                    }
                }
                checkpoints.insert(e.id, (i + 1, machine.clone()));
            }
        }
        Ok(Self {
            trace,
            checkpoints,
            current: None,
        })
    }
    pub fn seek(&mut self, event: u64) -> Result<Replay> {
        let target = self
            .trace
            .payload
            .events
            .binary_search_by_key(&event, |e| e.id)
            .map_err(|_| invalid("selected event does not exist"))?;
        let (id, (start, m)) = self
            .checkpoints
            .range(..=event)
            .next_back()
            .expect("initial checkpoint");
        let mut machine = m.clone();
        let mut applied = 0;
        for e in &self.trace.payload.events[*start..target + 1] {
            machine.apply(e, self.trace.payload.metadata.address_bits)?;
            applied += 1;
        }
        self.current = Some(event);
        Ok(Replay {
            last_event: Some(event),
            state: machine.state,
            unknown_observations: machine.unknown,
            checkpoint_used: if *id == 0 { None } else { Some(*id) },
            applied_events: applied,
        })
    }
    pub fn previous(&mut self) -> Result<Replay> {
        let current = self.current.ok_or_else(|| invalid("no current event"))?;
        let i = self
            .trace
            .payload
            .events
            .binary_search_by_key(&current, |e| e.id)
            .map_err(|_| invalid("current event missing"))?;
        let prior = i
            .checked_sub(1)
            .ok_or_else(|| invalid("already at first event"))?;
        self.seek(self.trace.payload.events[prior].id)
    }
    pub fn next_event(&mut self) -> Result<Replay> {
        let i = match self.current {
            None => 0,
            Some(id) => {
                self.trace
                    .payload
                    .events
                    .binary_search_by_key(&id, |e| e.id)
                    .map_err(|_| invalid("current event missing"))?
                    + 1
            }
        };
        let event = self
            .trace
            .payload
            .events
            .get(i)
            .ok_or_else(|| invalid("already at final event"))?
            .id;
        self.seek(event)
    }
}
/// Linear replay supports prefix investigation without verifying later execution events.
pub fn replay(trace: &Trace, until: Option<u64>) -> Result<Replay> {
    trace.validate()?;
    if until.is_some_and(|id| !trace.payload.events.iter().any(|e| e.id == id)) {
        return Err(invalid("selected event does not exist"));
    }
    let initial = trace
        .payload
        .checkpoints
        .iter()
        .find(|c| c.after_event == 0)
        .map(|c| c.state.clone())
        .unwrap_or_default();
    let mut machine = Machine::new(initial);
    let mut last = None;
    let mut applied = 0;
    let mut checkpoints: BTreeMap<u64, Vec<&Checkpoint>> = BTreeMap::new();
    for c in &trace.payload.checkpoints {
        checkpoints.entry(c.after_event).or_default().push(c);
    }
    for e in &trace.payload.events {
        if until.is_some_and(|id| e.id > id) {
            break;
        }
        machine.apply(e, trace.payload.metadata.address_bits)?;
        for c in checkpoints.get(&e.id).into_iter().flatten() {
            if c.state != machine.state {
                return Err(super::divergence(
                    e.id,
                    format!("checkpoint {}", c.id),
                    &c.state,
                    &machine.state,
                ));
            }
        }
        last = Some(e.id);
        applied += 1;
    }
    Ok(Replay {
        last_event: last,
        state: machine.state,
        unknown_observations: machine.unknown,
        checkpoint_used: None,
        applied_events: applied,
    })
}
