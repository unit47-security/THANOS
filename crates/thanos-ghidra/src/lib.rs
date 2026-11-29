//! Validated, bounded display plans consumed by the official Trace RMI Python client.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs::OpenOptions, io::Write, path::Path};
use thanos_core::{invalid, v2::State, ByteOrder, Result};
use thanos_trace::{sha256, Document};
pub const MAX_FRAMES: usize = 1024;
pub const MAX_PLAN_BYTES: usize = 16 * 1024 * 1024;
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub event: u64,
    pub state: State,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub plan_version: u32,
    pub source_sha256: String,
    pub source_schema: u32,
    pub language: String,
    pub compiler: String,
    pub layout_only: bool,
    pub register_map: BTreeMap<String, String>,
    pub frames: Vec<Frame>,
}
pub fn make_plan(bytes: &[u8], register_map: BTreeMap<String, String>) -> Result<Plan> {
    let doc = Document::from_bytes(bytes)?;
    let mut seen = std::collections::BTreeSet::new();
    for (source, target) in &register_map {
        if source.is_empty()
            || !source
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || ![
                "RAX", "RBX", "RCX", "RDX", "RSI", "RDI", "RBP", "RSP", "RIP", "R8", "R9", "R10",
                "R11", "R12", "R13", "R14", "R15",
            ]
            .contains(&target.as_str())
            || !seen.insert(target)
        {
            return Err(invalid(
                "unsupported or ambiguous explicit register mapping",
            ));
        }
    }
    let mut total_bytes = 0usize;
    let (source_schema, frames) = match doc {
        Document::V1(t) => {
            if t.payload.metadata.address_bits != 64
                || t.payload.metadata.byte_order != ByteOrder::Little
            {
                return Err(invalid(
                    "Ghidra display plan currently supports 64-bit little-endian traces only",
                ));
            }
            if t.payload.events.len() > MAX_FRAMES {
                return Err(invalid("Ghidra frame limit exceeded"));
            }
            let mut frames = Vec::new();
            for event in &t.payload.events {
                if event.id > i64::MAX as u64 {
                    return Err(invalid("Ghidra snapshot key exceeds signed 64-bit range"));
                }
                let r = thanos_replay::replay(&t, Some(event.id))?;
                total_bytes += r.state.memory.len();
                if total_bytes > 1_000_000 {
                    return Err(invalid(
                        "Ghidra aggregate memory observation limit exceeded",
                    ));
                }
                let mut state = State::default();
                if !r.state.memory.is_empty() {
                    state.memory.insert(1, r.state.memory);
                }
                if !r.state.registers.is_empty() {
                    state.registers.insert(1, r.state.registers);
                }
                frames.push(Frame {
                    event: event.id,
                    state,
                });
            }
            (1, frames)
        }
        Document::V2(t) => {
            if t.payload.metadata.address_bits != 64
                || t.payload.metadata.byte_order != ByteOrder::Little
            {
                return Err(invalid(
                    "Ghidra display plan currently supports 64-bit little-endian traces only",
                ));
            }
            if t.payload.events.len() > MAX_FRAMES {
                return Err(invalid("Ghidra frame limit exceeded"));
            }
            let mut session = thanos_replay::v2::Session::new(&t)?;
            let mut frames = Vec::new();
            for event in &t.payload.events {
                if event.id > i64::MAX as u64 {
                    return Err(invalid("Ghidra snapshot key exceeds signed 64-bit range"));
                }
                let r = session.seek(event.id)?;
                total_bytes += r.state.memory.values().map(|m| m.len()).sum::<usize>();
                if total_bytes > 1_000_000 {
                    return Err(invalid(
                        "Ghidra aggregate memory observation limit exceeded",
                    ));
                }
                frames.push(Frame {
                    event: event.id,
                    state: r.state,
                });
            }
            (2, frames)
        }
    };
    for frame in &frames {
        for name in frame
            .state
            .registers
            .values()
            .flat_map(|threads| threads.values())
            .flat_map(|registers| registers.keys())
        {
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                return Err(invalid(
                    "register name cannot be represented safely in a Ghidra key path",
                ));
            }
        }
    }
    if frames.is_empty() {
        return Err(invalid("cannot export an empty timeline"));
    }
    let plan = Plan {
        plan_version: 1,
        source_sha256: sha256(bytes),
        source_schema,
        language: "x86:LE:64:default".into(),
        compiler: "gcc".into(),
        layout_only: true,
        register_map,
        frames,
    };
    if serde_json::to_vec(&plan)
        .map_err(|e| invalid(e.to_string()))?
        .len()
        > MAX_PLAN_BYTES
    {
        return Err(invalid("Ghidra plan byte limit exceeded"));
    }
    Ok(plan)
}
pub fn save_plan(plan: &Plan, path: &Path) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(plan).map_err(|e| invalid(e.to_string()))?;
    if bytes.len() > MAX_PLAN_BYTES {
        return Err(invalid("formatted Ghidra plan byte limit exceeded"));
    }
    let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(&bytes)?;
    f.sync_all()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn byte_exact_display_states_and_explicit_mapping() {
        let plan = make_plan(
            include_bytes!("../../../fixtures/fixture.trace"),
            BTreeMap::from([("r0".into(), "RAX".into())]),
        )
        .unwrap();
        assert!(plan.layout_only);
        assert_eq!(
            plan.frames
                .iter()
                .find(|f| f.event == 11)
                .unwrap()
                .state
                .memory[&1][&4096],
            65
        );
        assert_eq!(
            plan.frames
                .iter()
                .find(|f| f.event == 12)
                .unwrap()
                .state
                .memory[&1][&4096],
            66
        );
    }
    #[test]
    fn unknown_bytes_stay_absent_after_unmap() {
        let p = make_plan(
            include_bytes!("../../../fixtures/scoped.trace"),
            BTreeMap::new(),
        )
        .unwrap();
        assert!(!p
            .frames
            .iter()
            .find(|f| f.event == 16)
            .unwrap()
            .state
            .memory[&1]
            .contains_key(&4097));
    }
    #[test]
    fn invalid_trace_or_register_mapping_cannot_export() {
        assert!(make_plan(b"{}", BTreeMap::new()).is_err());
        assert!(make_plan(
            include_bytes!("../../../fixtures/fixture.trace"),
            BTreeMap::from([("r0".into(), "FAKE".into())])
        )
        .is_err());
    }
    #[test]
    fn divergence_and_unsigned_snapshot_overflow_are_rejected() {
        let mut t =
            thanos_trace::Trace::from_bytes(include_bytes!("../../../fixtures/fixture.trace"))
                .unwrap();
        t.payload.events[2].kind = thanos_core::EventKind::Read {
            address: 4096,
            bytes: vec![99],
        };
        let bytes = thanos_trace::Trace::seal(t.payload)
            .unwrap()
            .to_bytes()
            .unwrap();
        assert!(make_plan(&bytes, BTreeMap::new()).is_err());
        let mut t =
            thanos_trace::Trace::from_bytes(include_bytes!("../../../fixtures/fixture.trace"))
                .unwrap();
        t.payload.events.truncate(1);
        t.payload.events[0].id = u64::MAX;
        let bytes = thanos_trace::Trace::seal(t.payload)
            .unwrap()
            .to_bytes()
            .unwrap();
        assert!(make_plan(&bytes, BTreeMap::new()).is_err());
    }
    #[test]
    fn unsafe_register_key_paths_are_rejected_before_rmi() {
        let mut t =
            thanos_trace::Trace::from_bytes(include_bytes!("../../../fixtures/fixture.trace"))
                .unwrap();
        if let thanos_core::EventKind::Register { name, .. } = &mut t.payload.events[0].kind {
            *name = "a.b".into();
        }
        let bytes = thanos_trace::Trace::seal(t.payload)
            .unwrap()
            .to_bytes()
            .unwrap();
        assert!(make_plan(&bytes, BTreeMap::new()).is_err());
    }
}
