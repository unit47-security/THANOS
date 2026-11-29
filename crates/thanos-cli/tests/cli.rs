use std::process::{Command, Output};
fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_thanos"))
        .args(args)
        .output()
        .unwrap()
}
fn fixture() -> String {
    format!(
        "{}/../../fixtures/fixture.trace",
        env!("CARGO_MANIFEST_DIR")
    )
}
#[test]
fn commands_and_repeatability() {
    for args in [
        vec!["doctor"],
        vec!["trace", "validate", &fixture()],
        vec!["replay", &fixture(), "--until", "12"],
        vec!["memory", "history", &fixture(), "--address", "0x1000"],
        vec!["provenance", &fixture(), "--event", "11"],
    ] {
        let mut args = args;
        args.push("--json");
        let o = cli(&args);
        assert!(o.status.success(), "{:?}", o);
        serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap();
    }
    let a = cli(&["replay", &fixture(), "--json"]);
    let b = cli(&["replay", &fixture(), "--json"]);
    assert_eq!(a.stdout, b.stdout);
    let v: serde_json::Value =
        serde_json::from_slice(&cli(&["provenance", &fixture(), "--event", "11", "--json"]).stdout)
            .unwrap();
    assert_eq!(v["origins"][0]["write_event"], 10);
}
#[test]
fn errors_have_consistent_codes() {
    for args in [
        vec!["nonsense"],
        vec!["replay", "missing.trace"],
        vec!["replay", &fixture(), "--until", "13"],
        vec!["memory", "history", &fixture(), "--address", "-1"],
    ] {
        let mut args = args;
        args.push("--json");
        let o = cli(&args);
        assert_eq!(o.status.code(), Some(2));
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(v["exit_code"], 2);
    }
}

#[test]
fn integrity_and_divergence_exit_codes() {
    let dir = std::env::temp_dir().join(format!("thanos-cli-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("negative.trace");
    let path = path.to_str().unwrap();
    let original = thanos_trace::Trace::load(fixture()).unwrap();
    let mut t = original.clone();
    t.payload.events[0].thread = 2;
    std::fs::write(path, serde_json::to_vec(&t).unwrap()).unwrap();
    let o = cli(&["trace", "validate", path, "--json"]);
    assert_eq!(o.status.code(), Some(3));
    let mut t = original;
    t.payload.events[2].kind = thanos_core::EventKind::Read {
        address: 4096,
        bytes: vec![99],
    };
    let t = thanos_trace::Trace::seal(t.payload).unwrap();
    std::fs::write(path, t.to_bytes().unwrap()).unwrap();
    let o = cli(&["replay", path, "--json"]);
    assert_eq!(o.status.code(), Some(4));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!(v["error"].as_str().unwrap().contains("event 11"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn scoped_cli_navigation_and_range_history() {
    let scoped = format!("{}/../../fixtures/scoped.trace", env!("CARGO_MANIFEST_DIR"));
    for args in [
        vec!["trace", "validate", &scoped],
        vec!["replay", &scoped, "--until", "13", "--from-checkpoint"],
        vec!["replay", "navigate", &scoped, "--events", "22,10,13,12"],
        vec![
            "memory",
            "history",
            &scoped,
            "--space",
            "1",
            "--address",
            "0x1000",
            "--length",
            "3",
        ],
        vec!["provenance", &scoped, "--event", "13"],
        vec!["rr", "probe", "--rr", "/nonexistent-thanos-rr"],
    ] {
        let mut args = args;
        args.push("--json");
        let o = cli(&args);
        assert!(o.status.success(), "{:?}", o);
        serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap();
    }
    let o = cli(&[
        "replay", &scoped, "--until", "10", "--until", "12", "--json",
    ]);
    assert_eq!(o.status.code(), Some(2));
}
