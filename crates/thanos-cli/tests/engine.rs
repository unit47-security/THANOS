use thanos_core::*;
use thanos_trace::Trace;
fn fixture() -> Trace {
    Trace::from_bytes(include_bytes!("../../../fixtures/fixture.trace")).unwrap()
}
fn reseal(t: Trace) -> Trace {
    Trace::seal(t.payload).unwrap()
}
fn write(id: u64, address: u64, bytes: Vec<u8>) -> Event {
    Event {
        id,
        thread: 1,
        checkpoint: None,
        kind: EventKind::Write {
            address,
            before: None,
            bytes,
        },
    }
}
fn read(id: u64, address: u64, bytes: Vec<u8>) -> Event {
    Event {
        id,
        thread: 1,
        checkpoint: None,
        kind: EventKind::Read { address, bytes },
    }
}
#[test]
fn canonical_roundtrip_artifact_and_tampering() {
    let t = fixture();
    let b = t.to_bytes().unwrap();
    assert_eq!(b, Trace::from_bytes(&b).unwrap().to_bytes().unwrap());
    t.verify_artifact(include_bytes!("../../../fixtures/original.txt"))
        .unwrap();
    assert!(t.verify_artifact(b"wrong").is_err());
    let mut t = t;
    t.payload.events[0].thread = 2;
    assert!(matches!(t.validate(), Err(Error::Integrity)));
}
#[test]
fn malformed_incompatible_and_limits() {
    for b in [
        b"".as_slice(),
        b"{}",
        b"[]",
        b"{\"schema_version\":1,\"schema_version\":1}",
        b"null",
    ] {
        assert!(Trace::from_bytes(b).is_err());
    }
    assert!(Trace::from_bytes(&vec![b' '; MAX_TRACE_BYTES as usize + 1]).is_err());
    let mut t = fixture();
    t.schema_version = 2;
    assert!(matches!(t.validate(), Err(Error::Version(2))));
    let mut t = fixture();
    t.payload.events[1].id = 9;
    assert!(Trace::seal(t.payload).is_err());
    let mut t = fixture();
    t.payload.events[0].thread = 0;
    assert!(Trace::seal(t.payload).is_err());
    let mut t = fixture();
    t.payload.events = vec![write(1, u64::MAX, vec![1, 2])];
    assert!(Trace::seal(t.payload).is_err());
    let mut t = fixture();
    t.payload.events = vec![write(1, 0, vec![])];
    assert!(Trace::seal(t.payload).is_err());
    let mut t = fixture();
    t.payload.metadata.backend = "rr".into();
    assert!(Trace::seal(t.payload).is_err());
}
#[test]
fn replay_first_divergence_and_selected_event() {
    let mut t = fixture();
    t.payload.events[2] = read(11, 4096, vec![99]);
    let t = reseal(t);
    assert!(matches!(
        thanos_replay::replay(&t, None),
        Err(Error::Divergence { event: 11, .. })
    ));
    assert_eq!(
        thanos_replay::replay(&t, Some(10)).unwrap().state.memory[&4096],
        65
    );
    assert!(thanos_replay::replay(&t, Some(8)).is_err());
}
#[test]
fn register_thread_isolation_and_checkpoints() {
    let mut t = fixture();
    t.payload.events = vec![
        Event {
            id: 1,
            thread: 1,
            checkpoint: None,
            kind: EventKind::Register {
                name: "r".into(),
                before: None,
                after: 4,
            },
        },
        Event {
            id: 2,
            thread: 2,
            checkpoint: None,
            kind: EventKind::Register {
                name: "r".into(),
                before: Some(8),
                after: 9,
            },
        },
    ];
    let t = reseal(t);
    let r = thanos_replay::replay(&t, None).unwrap();
    assert_eq!(r.state.registers[&1]["r"], 4);
    assert_eq!(r.state.registers[&2]["r"], 9);
    assert_eq!(r.unknown_observations, 1);
    let mut t = t;
    t.payload.checkpoints.push(Checkpoint {
        id: "end".into(),
        after_event: 2,
        state: r.state,
    });
    t.payload.events[1].checkpoint = Some("end".into());
    let t = reseal(t);
    thanos_replay::replay(&t, None).unwrap();
    let mut t = t;
    t.payload.checkpoints[0].state = State::default();
    assert!(matches!(
        thanos_replay::replay(&reseal(t), None),
        Err(Error::Divergence { event: 2, .. })
    ));
}
#[test]
fn overlapping_partial_writes_and_eviction() {
    let mut t = fixture();
    t.payload.events = vec![
        write(1, 4096, vec![1, 2, 3]),
        write(2, 4097, vec![4]),
        read(3, 4096, vec![1, 4, 3]),
    ];
    let t = reseal(t);
    let p = thanos_provenance::provenance(&t, 3, 10).unwrap();
    assert_eq!(
        p.origins.iter().map(|o| o.write_event).collect::<Vec<_>>(),
        vec![Some(1), Some(2), Some(1)]
    );
    assert!(!p.causal_inference);
    let p = thanos_provenance::provenance(&t, 3, 1).unwrap();
    assert_eq!(p.origins[0].write_event, None);
    assert_eq!(p.origins[1].write_event, Some(2));
    assert!(p.history_truncated);
    assert!(thanos_provenance::provenance(&t, 3, 0).is_err());
    assert!(thanos_provenance::provenance(&t, 2, 10).is_err());
}
#[test]
fn missing_and_conflicting_evidence_stays_unknown() {
    let mut t = fixture();
    t.payload.events = vec![
        write(1, 0, vec![1, 2]),
        Event {
            id: 2,
            thread: 1,
            checkpoint: None,
            kind: EventKind::Gap {
                address: 0,
                length: 1,
            },
        },
        read(3, 0, vec![1, 9, 0]),
    ];
    let t = reseal(t);
    let p = thanos_provenance::provenance(&t, 3, 10).unwrap();
    assert!(p.origins.iter().all(|o| o.write_event.is_none()));
    assert_eq!(p.origins[1].evidence, "conflicting_observation");
    assert!(matches!(
        thanos_replay::replay(&t, None),
        Err(Error::Divergence { event: 3, .. })
    ));
}
#[test]
fn history_is_bounded_and_replay_deterministic() {
    let t = fixture();
    let h = thanos_provenance::history(&t, 4096, 1).unwrap();
    assert!(h.truncated);
    assert_eq!(h.writes[0].event, 12);
    let a = thanos_replay::replay(&t, None).unwrap();
    assert_eq!(a, thanos_replay::replay(&t, None).unwrap());
    assert_eq!(a.state.memory[&4096], 66);
}

#[test]
fn initial_state_unknown_reads_and_before_assertions() {
    let mut t = fixture();
    let mut state = State::default();
    state.memory.insert(4096, 65);
    t.payload.checkpoints = vec![Checkpoint {
        id: "initial".into(),
        after_event: 0,
        state,
    }];
    t.payload.events = vec![
        read(1, 4096, vec![65]),
        read(2, 5000, vec![99]),
        write(3, 5000, vec![7]),
    ];
    let t = reseal(t);
    let r = thanos_replay::replay(&t, Some(2)).unwrap();
    assert_eq!(r.unknown_observations, 1);
    assert!(!r.state.memory.contains_key(&5000));
    assert_eq!(
        thanos_provenance::provenance(&t, 1, 10).unwrap().origins[0].write_event,
        None
    );
    let mut t = t;
    t.payload.events[2].kind = EventKind::Write {
        address: 4096,
        before: Some(vec![9]),
        bytes: vec![7],
    };
    assert!(matches!(
        thanos_replay::replay(&reseal(t), None),
        Err(Error::Divergence { event: 3, .. })
    ));
}
#[test]
fn register_mismatch_and_invalid_checkpoint_references() {
    let mut t = fixture();
    t.payload.events = vec![
        Event {
            id: 1,
            thread: 1,
            checkpoint: None,
            kind: EventKind::Register {
                name: "r".into(),
                before: None,
                after: 1,
            },
        },
        Event {
            id: 2,
            thread: 1,
            checkpoint: None,
            kind: EventKind::Register {
                name: "r".into(),
                before: Some(2),
                after: 3,
            },
        },
    ];
    let t = reseal(t);
    assert!(matches!(
        thanos_replay::replay(&t, None),
        Err(Error::Divergence { event: 2, .. })
    ));
    let mut t = t;
    t.payload.events[0].checkpoint = Some("missing".into());
    assert!(Trace::seal(t.payload).is_err());
    let mut t = fixture();
    t.payload.checkpoints = vec![
        Checkpoint {
            id: "a".into(),
            after_event: 0,
            state: State::default(),
        },
        Checkpoint {
            id: "b".into(),
            after_event: 0,
            state: State::default(),
        },
    ];
    assert!(Trace::seal(t.payload).is_err());
}

#[test]
fn conflicting_intermediate_read_prevents_old_write_attribution() {
    let mut t = fixture();
    t.payload.events = vec![
        write(1, 0, vec![1]),
        read(2, 0, vec![2]),
        read(3, 0, vec![1]),
    ];
    let t = reseal(t);
    assert_eq!(
        thanos_provenance::provenance(&t, 3, 10).unwrap().origins[0].write_event,
        None
    );
}
