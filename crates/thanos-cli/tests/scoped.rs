use thanos_core::{v2::*, Error};
use thanos_trace::{v2::Trace, Document};
fn fixture() -> Trace {
    Trace::from_bytes(include_bytes!("../../../fixtures/scoped.trace")).unwrap()
}
fn seal(t: Trace) -> Trace {
    Trace::seal(t.payload).unwrap()
}
#[test]
fn version_compatibility_and_canonical_roundtrip() {
    assert!(matches!(
        Document::from_bytes(include_bytes!("../../../fixtures/fixture.trace")).unwrap(),
        Document::V1(_)
    ));
    assert!(matches!(
        Document::from_bytes(include_bytes!("../../../fixtures/scoped.trace")).unwrap(),
        Document::V2(_)
    ));
    let t = fixture();
    let b = t.to_bytes().unwrap();
    assert_eq!(Trace::from_bytes(&b).unwrap().to_bytes().unwrap(), b);
    assert!(thanos_trace::Trace::from_bytes(&b).is_err());
    assert!(Trace::from_bytes(include_bytes!("../../../fixtures/fixture.trace")).is_err());
}
#[test]
fn checkpoint_seeks_and_backwards_navigation_equal_linear_replay() {
    let t = fixture();
    let mut session = thanos_replay::v2::Session::new(&t).unwrap();
    for e in [22, 10, 11, 12, 13, 16, 18, 20, 1] {
        let seek = session.seek(e).unwrap();
        let linear = thanos_replay::v2::replay(&t, Some(e)).unwrap();
        assert_eq!(seek.state, linear.state);
        assert_eq!(seek.unknown_observations, linear.unknown_observations);
    }
    let at12 = session.seek(12).unwrap();
    assert_eq!(at12.applied_events, 0);
    assert_eq!(at12.checkpoint_used, Some(12));
    assert_eq!(session.previous().unwrap().last_event, Some(11));
    assert_eq!(session.next_event().unwrap().last_event, Some(12));
    assert!(session.seek(8).is_err());
    session.seek(1).unwrap();
    assert!(session.previous().is_err());
}
#[test]
fn checkpoint_cannot_hide_bad_prefix_or_bad_later_checkpoint() {
    let mut t = fixture();
    t.payload
        .events
        .iter_mut()
        .find(|e| e.id == 11)
        .unwrap()
        .kind = EventKind::Read {
        address: 4096,
        bytes: vec![0],
    };
    let t = seal(t);
    assert!(matches!(
        thanos_replay::v2::Session::new(&t),
        Err(Error::Divergence { event: 11, .. })
    ));
    assert!(thanos_replay::v2::replay(&t, Some(10)).is_ok());
    let mut t = fixture();
    t.payload.checkpoints[1]
        .state
        .memory
        .get_mut(&1)
        .unwrap()
        .insert(4097, 99);
    assert!(matches!(
        thanos_replay::v2::Session::new(&seal(t)),
        Err(Error::Divergence { event: 12, .. })
    ));
}
#[test]
fn process_space_and_register_isolation() {
    let t = fixture();
    let r = thanos_replay::v2::replay(&t, None).unwrap();
    assert_eq!(r.state.memory[&2][&4096], 90);
    assert!(!r.state.memory[&1].contains_key(&4096));
    assert_eq!(r.state.registers[&1][&1]["r0"], 1);
    assert_eq!(r.state.registers[&2][&1]["r0"], 9);
    let p = thanos_provenance::v2::provenance(&t, 18, 1024).unwrap();
    assert_eq!(p.address_space, 2);
    assert_eq!(p.origins[0].write_event, Some(17));
    let mut t = t;
    t.payload.events[0].address_space = 2;
    assert!(Trace::seal(t.payload).is_err());
}
#[test]
fn range_history_and_lifetime_invalidation() {
    let t = fixture();
    let p = thanos_provenance::v2::provenance(&t, 13, 1024).unwrap();
    assert_eq!(
        p.origins.iter().map(|o| o.write_event).collect::<Vec<_>>(),
        vec![Some(10), Some(12), Some(10)]
    );
    let p = thanos_provenance::v2::provenance(&t, 16, 1024).unwrap();
    assert_eq!(p.origins[0].write_event, None);
    assert_eq!(p.origins[0].evidence, "new_mapping_without_write_origin");
    let p = thanos_provenance::v2::provenance(&t, 20, 1024).unwrap();
    assert_eq!(p.origins[0].evidence, "missing_write_evidence");
    assert!(!p.causal_inference);
    let h = thanos_provenance::v2::history(&t, 1, 4096, 3, 1024).unwrap();
    assert!(h
        .entries
        .iter()
        .any(|e| e.evidence == "unmap_invalidates_origin"));
    assert!(h.entries.iter().all(|e| e.process == 1));
    let h = thanos_provenance::v2::history(&t, 1, 4096, 3, 1).unwrap();
    assert!(h.truncated);
    assert_eq!(h.entries.len(), 1);
    assert!(thanos_provenance::v2::history(&t, 99, 4096, 1, 1).is_err());
}
#[test]
fn sampled_coverage_eviction_and_prior_conflict_are_conservative() {
    let mut t = fixture();
    t.payload.metadata.memory_coverage = Coverage::Sampled;
    let t = seal(t);
    let p = thanos_provenance::v2::provenance(&t, 11, 1024).unwrap();
    assert_eq!(p.origins[0].write_event, None);
    assert_eq!(p.origins[0].candidate_write_event, Some(10));
    let t = fixture();
    let p = thanos_provenance::v2::provenance(&t, 13, 1).unwrap();
    assert_eq!(p.origins[0].evidence, "history_evicted");
    assert_eq!(p.origins[1].write_event, Some(12));
    let mut t = t;
    t.payload
        .events
        .iter_mut()
        .find(|e| e.id == 11)
        .unwrap()
        .kind = EventKind::Read {
        address: 4096,
        bytes: vec![0],
    };
    let t = seal(t);
    let p = thanos_provenance::v2::provenance(&t, 13, 1024).unwrap();
    assert_eq!(p.origins[0].write_event, None);
    assert_eq!(p.origins[0].evidence, "prior_conflicting_observation");
}
#[test]
fn duplicate_keys_and_numeric_aliases_are_rejected() {
    let bytes = include_str!("../../../fixtures/scoped.trace");
    let duplicate = bytes.replacen(
        "\"schema_version\":2",
        "\"schema_version\":2,\"schema_version\":2",
        1,
    );
    assert!(matches!(
        Trace::from_bytes(duplicate.as_bytes()),
        Err(Error::Invalid(_))
    ));
    let alias = bytes.replacen("\"4096\":65", "\"04096\":65", 1);
    assert!(matches!(
        Trace::from_bytes(alias.as_bytes()),
        Err(Error::Invalid(_))
    ));
    let duplicate = bytes.replacen("\"4096\":65", "\"4096\":65,\"4096\":65", 1);
    assert!(matches!(
        Trace::from_bytes(duplicate.as_bytes()),
        Err(Error::Invalid(_))
    ));
    let mut t = fixture();
    t.payload.checkpoints[0]
        .state
        .registers
        .get_mut(&1)
        .unwrap()
        .get_mut(&1)
        .unwrap()
        .insert("00".into(), 8);
    let t = seal(t);
    assert!(Trace::from_bytes(&t.to_bytes().unwrap()).is_ok());
}
#[test]
fn overlapping_maps_permissions_and_invalid_unmaps_fail_explicitly() {
    let mut t = fixture();
    t.payload.events[1].process = 1;
    t.payload.events[1].address_space = 1;
    t.payload.checkpoints.clear();
    for e in &mut t.payload.events {
        e.checkpoint = None;
    }
    let t = seal(t);
    assert!(thanos_replay::v2::replay(&t, None).is_err());
    let mut t = fixture();
    if let EventKind::Map { mapping } = &mut t.payload.events[0].kind {
        mapping.write = false;
    }
    let t = seal(t);
    assert!(thanos_replay::v2::replay(&t, None).is_err());
    let mut t = fixture();
    t.payload
        .events
        .iter_mut()
        .find(|e| e.id == 14)
        .unwrap()
        .kind = EventKind::Unmap {
        address: 4096,
        length: 17,
    };
    let t = seal(t);
    assert!(thanos_replay::v2::replay(&t, None).is_err());
}
#[test]
fn upper_address_boundary_and_collection_limits() {
    let mut t = fixture();
    t.payload.checkpoints.clear();
    t.payload.events = vec![
        Event {
            id: 1,
            process: 1,
            thread: 1,
            address_space: 1,
            checkpoint: None,
            kind: EventKind::Map {
                mapping: Mapping {
                    address: u64::MAX,
                    length: 1,
                    read: true,
                    write: true,
                    execute: false,
                },
            },
        },
        Event {
            id: 2,
            process: 1,
            thread: 1,
            address_space: 1,
            checkpoint: None,
            kind: EventKind::Write {
                address: u64::MAX,
                before: None,
                bytes: vec![7],
            },
        },
        Event {
            id: 3,
            process: 1,
            thread: 1,
            address_space: 1,
            checkpoint: None,
            kind: EventKind::Unmap {
                address: u64::MAX,
                length: 1,
            },
        },
    ];
    let t = seal(t);
    assert!(thanos_replay::v2::replay(&t, None)
        .unwrap()
        .state
        .memory
        .is_empty());
    let mut t = fixture();
    let c = t.payload.checkpoints[0].clone();
    t.payload.checkpoints = vec![c; 257];
    assert!(Trace::seal(t.payload).is_err());
}
