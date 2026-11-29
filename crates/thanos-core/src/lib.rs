//! Shared versioned model. No native execution is performed.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_TRACE_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_EVENTS: usize = 100_000;
pub const MAX_ACCESS_BYTES: usize = 4096;
pub const MAX_MODELED_BYTES: usize = 1_000_000;
pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid trace: {0}")]
    Invalid(String),
    #[error("unsupported schema version {0}")]
    Version(u32),
    #[error("trace integrity mismatch")]
    Integrity,
    #[error("event {event}: divergence in {subject}; expected {expected}, observed {actual}")]
    Divergence {
        event: u64,
        subject: String,
        expected: String,
        actual: String,
    },
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub execution_id: String,
    pub session_id: String,
    pub architecture: String,
    pub platform: String,
    pub address_bits: u8,
    pub byte_order: ByteOrder,
    pub backend: String,
    pub artifact_sha256: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ByteOrder {
    Little,
    Big,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub metadata: Metadata,
    pub checkpoints: Vec<Checkpoint>,
    pub events: Vec<Event>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub id: String,
    pub after_event: u64,
    pub state: State,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub memory: BTreeMap<u64, u8>,
    pub registers: BTreeMap<u64, BTreeMap<String, u64>>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub id: u64,
    pub thread: u64,
    pub checkpoint: Option<String>,
    pub kind: EventKind,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum EventKind {
    Instruction {
        address: u64,
        bytes: Vec<u8>,
    },
    Register {
        name: String,
        before: Option<u64>,
        after: u64,
    },
    Read {
        address: u64,
        bytes: Vec<u8>,
    },
    Write {
        address: u64,
        before: Option<Vec<u8>>,
        bytes: Vec<u8>,
    },
    /// Explicitly missing write evidence: invalidate known values and origins.
    Gap {
        address: u64,
        length: u32,
    },
}
pub fn invalid(s: impl Into<String>) -> Error {
    Error::Invalid(s.into())
}
pub fn addresses(address: u64, len: usize, bits: u8) -> Result<std::ops::RangeInclusive<u64>> {
    if len == 0 || len > MAX_ACCESS_BYTES {
        return Err(invalid("invalid access length"));
    }
    let end = address
        .checked_add((len - 1) as u64)
        .ok_or_else(|| invalid("address overflow"))?;
    if bits != 32 && bits != 64 {
        return Err(invalid("address_bits must be 32 or 64"));
    }
    if bits == 32 && end > u32::MAX as u64 {
        return Err(invalid("address exceeds architecture width"));
    }
    Ok(address..=end)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checked_address_boundaries() {
        assert!(addresses(u64::MAX, 1, 64).is_ok());
        assert!(addresses(u64::MAX, 2, 64).is_err());
        assert!(addresses(u32::MAX as u64, 2, 32).is_err());
        assert!(addresses(0, MAX_ACCESS_BYTES + 1, 64).is_err());
        assert!(addresses(0, 1, 16).is_err());
    }
}

pub mod v2;
