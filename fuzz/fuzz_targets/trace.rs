#![no_main]
use libfuzzer_sys::fuzz_target;
use thanos_core::v2::EventKind;
use thanos_trace::{v2::Trace, Document};
fuzz_target!(|data: &[u8]| {
    // Raw malformed-input and typed roundtrip exploration.
    if let Ok(doc) = Document::from_bytes(data) {
        match doc {
            Document::V1(t) => {
                assert!(Document::from_bytes(&t.to_bytes().unwrap()).is_ok());
                let _ = thanos_replay::replay(&t, None);
            }
            Document::V2(t) => {
                assert!(Document::from_bytes(&t.to_bytes().unwrap()).is_ok());
                let _ = thanos_replay::v2::replay(&t, None);
            }
        }
    }
    // Re-sealed structural mutations reach replay/provenance beyond the integrity gate.
    if data.len() >= 10 {
        let mut t = Trace::from_bytes(include_bytes!("../../fixtures/scoped.trace")).unwrap();
        let i = data[0] as usize % t.payload.events.len();
        let n = u64::from_le_bytes(data[2..10].try_into().unwrap());
        match data[1] % 7 {
            0 => t.payload.events[i].id = n,
            1 => t.payload.events[i].address_space = n,
            2 => {
                t.payload.events[i].kind = EventKind::Unmap {
                    address: n,
                    length: data[0] as u64 + 1,
                }
            }
            3 => {
                t.payload.events[i].kind = EventKind::Write {
                    address: n,
                    before: None,
                    bytes: data[..data.len().min(4096)].to_vec(),
                }
            }
            4 => {
                t.payload.events[i].kind = EventKind::Gap {
                    address: n,
                    length: data[0] as u32,
                }
            }
            5 => t.payload.checkpoints[0]
                .state
                .memory
                .get_mut(&1)
                .unwrap()
                .insert(4096, data[0])
                .map(|_| ())
                .unwrap_or(()),
            _ => {
                t.payload.checkpoints.clear();
                for e in &mut t.payload.events {
                    e.checkpoint = None;
                }
            }
        }
        if let Ok(t) = Trace::seal(t.payload) {
            let _ = thanos_replay::v2::replay(&t, None);
            if let Ok(mut session) = thanos_replay::v2::Session::new(&t) {
                for event in &t.payload.events {
                    let _ = session.seek(event.id);
                }
            }
            let _ = thanos_provenance::v2::provenance(&t, 13, 2);
            let _ = thanos_provenance::v2::history(&t, 1, 4096, 3, 2);
        }
    }
});
