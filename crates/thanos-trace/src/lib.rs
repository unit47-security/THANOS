//! Canonical typed JSON envelope and SHA-256 integrity (not authentication).
mod strict;
pub mod v2;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};
use thanos_core::*;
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
pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn hash(version: u32, payload: &Payload) -> Result<String> {
    Ok(sha256(
        &serde_json::to_vec(&Signed {
            schema_version: version,
            payload,
        })
        .map_err(|e| invalid(e.to_string()))?,
    ))
}
fn is_hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
impl Trace {
    pub fn seal(payload: Payload) -> Result<Self> {
        let t = Self {
            schema_version: SCHEMA_VERSION,
            integrity_sha256: hash(SCHEMA_VERSION, &payload)?,
            payload,
        };
        t.validate()?;
        Ok(t)
    }
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(Error::Version(self.schema_version));
        }
        if !is_hash(&self.integrity_sha256)
            || hash(self.schema_version, &self.payload)? != self.integrity_sha256
        {
            return Err(Error::Integrity);
        }
        let m = &self.payload.metadata;
        for s in [&m.execution_id, &m.session_id, &m.architecture, &m.platform] {
            if s.is_empty() || s.len() > 128 || s.chars().any(char::is_control) {
                return Err(invalid("invalid metadata identifier"));
            }
        }
        if m.backend != "synthetic-v1" {
            return Err(invalid("unsupported backend"));
        }
        if !is_hash(&m.artifact_sha256) {
            return Err(invalid("invalid artifact SHA-256"));
        }
        if m.address_bits != 32 && m.address_bits != 64 {
            return Err(invalid("invalid address width"));
        }
        if self.payload.events.len() > MAX_EVENTS {
            return Err(invalid("event limit exceeded"));
        }
        let mut ids = BTreeSet::new();
        let mut previous = 0;
        for e in &self.payload.events {
            if e.id <= previous || e.thread == 0 {
                return Err(invalid(
                    "event IDs must strictly increase; thread IDs must be nonzero",
                ));
            }
            previous = e.id;
            ids.insert(e.id);
            match &e.kind {
                EventKind::Instruction { address, bytes } | EventKind::Read { address, bytes } => {
                    addresses(*address, bytes.len(), m.address_bits)?;
                }
                EventKind::Write {
                    address,
                    before,
                    bytes,
                } => {
                    addresses(*address, bytes.len(), m.address_bits)?;
                    if before.as_ref().is_some_and(|v| v.len() != bytes.len()) {
                        return Err(invalid("write before length mismatch"));
                    }
                }
                EventKind::Gap { address, length } => {
                    addresses(*address, *length as usize, m.address_bits)?;
                }
                EventKind::Register { name, .. } => {
                    if name.is_empty() || name.len() > 64 {
                        return Err(invalid("invalid register name"));
                    }
                }
            }
        }
        if self
            .payload
            .checkpoints
            .iter()
            .filter(|c| c.after_event == 0)
            .count()
            > 1
        {
            return Err(invalid("multiple initial checkpoints"));
        }
        let mut checkpoints = BTreeMap::new();
        for c in &self.payload.checkpoints {
            if c.id.is_empty()
                || checkpoints.insert(&c.id, c.after_event).is_some()
                || (c.after_event != 0 && !ids.contains(&c.after_event))
            {
                return Err(invalid("invalid checkpoint"));
            }
            if c.state.memory.len() > MAX_MODELED_BYTES {
                return Err(invalid("checkpoint memory limit"));
            }
            for a in c.state.memory.keys() {
                addresses(*a, 1, m.address_bits)?;
            }
            if c.state
                .registers
                .values()
                .flat_map(|r| r.keys())
                .any(|n| n.is_empty() || n.len() > 64)
            {
                return Err(invalid("invalid checkpoint register name"));
            }
            if c.state.registers.keys().any(|t| *t == 0) {
                return Err(invalid("invalid checkpoint thread"));
            }
        }
        for e in &self.payload.events {
            if let Some(id) = &e.checkpoint {
                if checkpoints.get(id) != Some(&e.id) {
                    return Err(invalid(
                        "checkpoint reference must identify state after this event",
                    ));
                }
            }
        }
        Ok(())
    }
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|e| invalid(e.to_string()))?;
        if bytes.len() as u64 > MAX_TRACE_BYTES {
            return Err(invalid("trace byte limit exceeded"));
        }
        Ok(bytes)
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() as u64 > MAX_TRACE_BYTES {
            return Err(invalid("trace byte limit exceeded"));
        }
        strict::check(bytes)?;
        let t: Self =
            serde_json::from_slice(bytes).map_err(|e| invalid(format!("malformed JSON: {e}")))?;
        t.validate()?;
        Ok(t)
    }
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(MAX_TRACE_BYTES + 1)
            .read_to_end(&mut bytes)?;
        Self::from_bytes(&bytes)
    }
    pub fn verify_artifact(&self, bytes: &[u8]) -> Result<()> {
        self.validate()?;
        if sha256(bytes) != self.payload.metadata.artifact_sha256 {
            return Err(invalid("artifact SHA-256 mismatch"));
        }
        Ok(())
    }
}

/// Version dispatcher; both versions retain their original wire semantics.
pub enum Document {
    V1(Trace),
    V2(v2::Trace),
}
impl Document {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        strict::check(bytes)?;
        #[derive(Deserialize)]
        struct Header {
            schema_version: u32,
        }
        let h: Header = serde_json::from_slice(bytes).map_err(|e| invalid(e.to_string()))?;
        match h.schema_version {
            1 => Ok(Self::V1(Trace::from_bytes(bytes)?)),
            2 => Ok(Self::V2(v2::Trace::from_bytes(bytes)?)),
            v => Err(Error::Version(v)),
        }
    }
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let mut b = Vec::new();
        std::fs::File::open(path)?
            .take(MAX_TRACE_BYTES + 1)
            .read_to_end(&mut b)?;
        Self::from_bytes(&b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sha256_known_answer() {
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
    #[test]
    fn reject_unknown_fields() {
        let bytes = include_bytes!("../../../fixtures/fixture.trace");
        let mut value: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        value["payload"]["events"][0]["unexpected"] = true.into();
        assert!(Trace::from_bytes(&serde_json::to_vec(&value).unwrap()).is_err());
    }
}
