//! Scoped version 2 format. Version 1 is intentionally not reinterpreted as v2.
use crate::{sha256, strict};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};
use thanos_core::v2::*;
use thanos_core::{
    addresses, invalid, Error, Result, MAX_EVENTS, MAX_MODELED_BYTES, MAX_TRACE_BYTES,
};
pub const VERSION: u32 = 2;
pub const MAX_CHECKPOINTS: usize = 256;
pub const MAX_IDENTITIES: usize = 4096;
pub const MAX_MAPPINGS: usize = 4096;
pub const MAX_REGISTERS: usize = 100_000;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    pub schema_version: u32,
    pub payload: Payload,
    pub integrity_sha256: String,
}
#[derive(Serialize)]
struct Signed<'a> {
    schema_version: u32,
    payload: &'a Payload,
}
pub fn identifier(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_control)
}
pub fn range(address: u64, length: u64, bits: u8) -> Result<(u64, u64)> {
    if length == 0 {
        return Err(invalid("empty range"));
    }
    let end = address
        .checked_add(length - 1)
        .ok_or_else(|| invalid("range overflow"))?;
    if bits != 32 && bits != 64 {
        return Err(invalid("invalid address width"));
    }
    if bits == 32 && end > u32::MAX as u64 {
        return Err(invalid("address exceeds width"));
    }
    Ok((address, end))
}
pub fn overlaps(a: (u64, u64), b: (u64, u64)) -> bool {
    a.0 <= b.1 && b.0 <= a.1
}
pub fn validate_state(state: &State, p: &Payload) -> Result<()> {
    if state.memory.values().map(|m| m.len()).sum::<usize>() > MAX_MODELED_BYTES {
        return Err(invalid("modeled memory limit exceeded"));
    }
    if state.mappings.values().map(Vec::len).sum::<usize>() > MAX_MAPPINGS {
        return Err(invalid("mapping limit exceeded"));
    }
    if state
        .registers
        .values()
        .flat_map(|t| t.values())
        .map(|r| r.len())
        .sum::<usize>()
        > MAX_REGISTERS
    {
        return Err(invalid("register limit exceeded"));
    }
    for (space, maps) in &state.mappings {
        if !p.address_spaces.contains(space) {
            return Err(invalid("unknown mapped address space"));
        }
        let mut previous = None;
        for m in maps {
            let r = range(m.address, m.length, p.metadata.address_bits)?;
            if previous.is_some_and(|end| r.0 <= end) {
                return Err(invalid("mappings must be sorted and nonoverlapping"));
            }
            previous = Some(r.1);
        }
    }
    for (space, mem) in &state.memory {
        if !p.address_spaces.contains(space) {
            return Err(invalid("unknown memory address space"));
        }
        for a in mem.keys() {
            range(*a, 1, p.metadata.address_bits)?;
            if !state.mappings.get(space).is_some_and(|maps| {
                maps.iter()
                    .any(|m| *a >= m.address && *a - m.address < m.length)
            }) {
                return Err(invalid("checkpoint memory is unmapped"));
            }
        }
    }
    for (process, threads) in &state.registers {
        if !p.processes.iter().any(|x| x.id == *process) || threads.keys().any(|t| *t == 0) {
            return Err(invalid("unknown register process/thread"));
        }
        if threads
            .values()
            .flat_map(|r| r.keys())
            .any(|n| !identifier(n) || n.len() > 64)
        {
            return Err(invalid("invalid register name"));
        }
    }
    Ok(())
}
impl Trace {
    fn digest(&self) -> Result<String> {
        Ok(sha256(
            &serde_json::to_vec(&Signed {
                schema_version: self.schema_version,
                payload: &self.payload,
            })
            .map_err(|e| invalid(e.to_string()))?,
        ))
    }
    pub fn seal(payload: Payload) -> Result<Self> {
        let mut t = Self {
            schema_version: VERSION,
            payload,
            integrity_sha256: String::new(),
        };
        t.integrity_sha256 = t.digest()?;
        t.validate()?;
        Ok(t)
    }
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != VERSION {
            return Err(Error::Version(self.schema_version));
        }
        if self.digest()? != self.integrity_sha256 {
            return Err(Error::Integrity);
        }
        let p = &self.payload;
        let m = &p.metadata;
        if [&m.execution_id, &m.session_id, &m.architecture, &m.platform]
            .iter()
            .any(|s| !identifier(s))
        {
            return Err(invalid("invalid metadata identifier"));
        }
        range(0, 1, m.address_bits)?;
        if m.backend != "synthetic-v2" {
            return Err(invalid("unsupported v2 backend"));
        }
        if !crate::is_hash(&m.artifact_sha256) {
            return Err(invalid("invalid artifact hash"));
        }
        if p.events.len() > MAX_EVENTS
            || p.checkpoints.len() > MAX_CHECKPOINTS
            || p.processes.len() > MAX_IDENTITIES
            || p.address_spaces.len() > MAX_IDENTITIES
        {
            return Err(invalid("trace collection limit exceeded"));
        }
        let spaces: BTreeSet<_> = p.address_spaces.iter().copied().collect();
        if spaces.len() != p.address_spaces.len() || spaces.contains(&0) || spaces.is_empty() {
            return Err(invalid("invalid address space identities"));
        }
        let mut processes = BTreeMap::new();
        for process in &p.processes {
            if process.id == 0
                || !spaces.contains(&process.address_space)
                || processes
                    .insert(process.id, process.address_space)
                    .is_some()
            {
                return Err(invalid("invalid process identities"));
            }
        }
        if processes.is_empty() {
            return Err(invalid("no processes"));
        }
        let mut previous = 0;
        let mut ids = BTreeSet::new();
        for e in &p.events {
            if e.id <= previous
                || e.thread == 0
                || processes.get(&e.process) != Some(&e.address_space)
            {
                return Err(invalid("invalid event order or scope"));
            }
            previous = e.id;
            ids.insert(e.id);
            match &e.kind {
                EventKind::Read { address, bytes } | EventKind::Instruction { address, bytes } => {
                    addresses(*address, bytes.len(), m.address_bits)?;
                }
                EventKind::Write {
                    address,
                    before,
                    bytes,
                } => {
                    addresses(*address, bytes.len(), m.address_bits)?;
                    if before.as_ref().is_some_and(|b| b.len() != bytes.len()) {
                        return Err(invalid("before length mismatch"));
                    }
                }
                EventKind::Gap { address, length } => {
                    addresses(*address, *length as usize, m.address_bits)?;
                }
                EventKind::Map { mapping } => {
                    range(mapping.address, mapping.length, m.address_bits)?;
                }
                EventKind::Unmap { address, length } => {
                    range(*address, *length, m.address_bits)?;
                }
                EventKind::Register { name, .. } => {
                    if !identifier(name) || name.len() > 64 {
                        return Err(invalid("invalid register name"));
                    }
                }
            }
        }
        let mut checkpoints = BTreeMap::new();
        let mut initial = 0;
        for c in &p.checkpoints {
            if !identifier(&c.id)
                || checkpoints.insert(&c.id, c.after_event).is_some()
                || (c.after_event != 0 && !ids.contains(&c.after_event))
            {
                return Err(invalid("invalid checkpoint identity/event"));
            }
            if c.after_event == 0 {
                initial += 1;
            }
            validate_state(&c.state, p)?;
        }
        if initial > 1 {
            return Err(invalid("multiple initial checkpoints"));
        }
        for e in &p.events {
            if e.checkpoint
                .as_ref()
                .is_some_and(|id| checkpoints.get(id) != Some(&e.id))
            {
                return Err(invalid("checkpoint reference mismatch"));
            }
        }
        Ok(())
    }
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let b = serde_json::to_vec(self).map_err(|e| invalid(e.to_string()))?;
        if b.len() as u64 > MAX_TRACE_BYTES {
            return Err(invalid("trace byte limit exceeded"));
        }
        Ok(b)
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        strict::check(bytes)?;
        let t: Self = serde_json::from_slice(bytes).map_err(|e| invalid(e.to_string()))?;
        t.validate()?;
        Ok(t)
    }
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let mut b = Vec::new();
        std::fs::File::open(path)?
            .take(MAX_TRACE_BYTES + 1)
            .read_to_end(&mut b)?;
        Self::from_bytes(&b)
    }
    pub fn verify_artifact(&self, bytes: &[u8]) -> Result<()> {
        self.validate()?;
        if sha256(bytes) != self.payload.metadata.artifact_sha256 {
            return Err(invalid("artifact SHA-256 mismatch"));
        }
        Ok(())
    }
}
