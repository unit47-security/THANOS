//! Version 2: explicit process/address-space scope and observation coverage.
use crate::ByteOrder;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
    pub memory_coverage: Coverage,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Coverage {
    Complete,
    Sampled,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Process {
    pub id: u64,
    pub address_space: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub metadata: Metadata,
    pub processes: Vec<Process>,
    pub address_spaces: Vec<u64>,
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
    pub memory: BTreeMap<u64, BTreeMap<u64, u8>>,
    pub registers: BTreeMap<u64, BTreeMap<u64, BTreeMap<String, u64>>>,
    pub mappings: BTreeMap<u64, Vec<Mapping>>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub address: u64,
    pub length: u64,
    pub read: bool,
    pub write: bool,
    pub execute: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub id: u64,
    pub process: u64,
    pub thread: u64,
    pub address_space: u64,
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
    Gap {
        address: u64,
        length: u32,
    },
    Map {
        mapping: Mapping,
    },
    Unmap {
        address: u64,
        length: u64,
    },
}
