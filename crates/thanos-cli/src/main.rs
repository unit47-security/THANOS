use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};
use thanos_core::{invalid, Error, Result};
use thanos_trace::Document;
const HELP:&str="thanos doctor | trace validate FILE [--artifact FILE] | replay FILE [--until EVENT] [--from-checkpoint] | replay navigate FILE --events ID,ID | memory history FILE --address ADDRESS [--space ID] [--length N] [--capacity N] | provenance FILE --event EVENT [--capacity N] | ghidra plan FILE --output NEW_JSON [--register-map r0=RAX] | rr probe [--rr PATH] | rr record-fixture --output DIR [--rr PATH] | rr replay-compare RECORDING --output NEW_DIR [--rr PATH] | rr verify DIR\nGlobal: --json. Exit codes: 0 success, 2 invalid input/I/O/backend, 3 integrity/schema, 4 divergence. Native rr accepts only the original built-in fixture.";
fn number(s: &str) -> Result<u64> {
    if let Some(s) = s.strip_prefix("0x") {
        u64::from_str_radix(s, 16)
    } else {
        s.parse()
    }
    .map_err(|_| invalid("invalid unsigned number"))
}
fn opts<'a>(args: &'a [String], allowed: &[&str]) -> Result<BTreeMap<&'a str, &'a str>> {
    let mut out = BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        let k = args[i].as_str();
        if !allowed.contains(&k) {
            return Err(invalid(format!("unknown option {k}")));
        }
        let value = if k == "--from-checkpoint" {
            "true"
        } else {
            i += 1;
            args.get(i)
                .ok_or_else(|| invalid("missing option value"))?
                .as_str()
        };
        if out.insert(k, value).is_some() {
            return Err(invalid("duplicate option"));
        }
        i += 1;
    }
    Ok(out)
}
fn needed<'a>(opts: &BTreeMap<&str, &'a str>, key: &str) -> Result<&'a str> {
    opts.get(key)
        .copied()
        .ok_or_else(|| invalid(format!("missing {key}")))
}
fn size(opts: &BTreeMap<&str, &str>, key: &str, default: usize) -> Result<usize> {
    opts.get(key)
        .map(|s| number(s).and_then(|n| usize::try_from(n).map_err(|_| invalid("size overflow"))))
        .unwrap_or(Ok(default))
}
fn rr_path<'a>(opts: &BTreeMap<&str, &'a str>) -> &'a Path {
    Path::new(opts.get("--rr").copied().unwrap_or("/usr/bin/rr"))
}
fn run(args: &[String]) -> Result<Value> {
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["doctor"] => Ok(
            json!({"schema_versions":[1,2],"backends":["synthetic-v1","synthetic-v2"],"native_recording":"original_fixture_only_experimental","rr":thanos_rr::probe(Path::new("/usr/bin/rr")),"qemu":"not_implemented","ghidra":{"export_code":true,"requires_external_ghidra":true,"availability_checked":false},"host_os":std::env::consts::OS,"host_arch":std::env::consts::ARCH}),
        ),
        ["trace", "validate", path, ..] => {
            let options = opts(&args[3..], &["--artifact"])?;
            let artifact = options.get("--artifact").map(std::fs::read).transpose()?;
            match Document::load(path)? {
                Document::V1(t) => {
                    if let Some(b) = &artifact {
                        t.verify_artifact(b)?;
                    }
                    Ok(
                        json!({"valid":true,"schema_version":1,"events":t.payload.events.len(),"artifact_verified":artifact.is_some()}),
                    )
                }
                Document::V2(t) => {
                    if let Some(b) = &artifact {
                        t.verify_artifact(b)?;
                    }
                    Ok(
                        json!({"valid":true,"schema_version":2,"events":t.payload.events.len(),"artifact_verified":artifact.is_some()}),
                    )
                }
            }
        }
        ["replay", "navigate", path, ..] => {
            let options = opts(&args[3..], &["--events"])?;
            let events = needed(&options, "--events")?
                .split(',')
                .map(number)
                .collect::<Result<Vec<_>>>()?;
            if events.is_empty() || events.len() > 256 {
                return Err(invalid("navigation limit is 1..256 events"));
            }
            let Document::V2(t) = Document::load(path)? else {
                return Err(invalid("checkpoint navigation requires v2"));
            };
            let mut session = thanos_replay::v2::Session::new(&t)?;
            let mut results = Vec::new();
            for e in events {
                results.push(session.seek(e)?);
            }
            Ok(json!({"navigation":results,"prefix_fully_verified":true}))
        }
        ["replay", path, ..] => {
            let options = opts(&args[2..], &["--until", "--from-checkpoint"])?;
            let until = options.get("--until").map(|s| number(s)).transpose()?;
            match Document::load(path)? {
                Document::V1(t) => {
                    if options.contains_key("--from-checkpoint") {
                        return Err(invalid("checkpoint navigation requires v2"));
                    }
                    Ok(json!(thanos_replay::replay(&t, until)?))
                }
                Document::V2(t) => {
                    if options.contains_key("--from-checkpoint") {
                        let event = until
                            .or_else(|| t.payload.events.last().map(|e| e.id))
                            .ok_or_else(|| invalid("empty trace"))?;
                        Ok(json!(thanos_replay::v2::Session::new(&t)?.seek(event)?))
                    } else {
                        Ok(json!(thanos_replay::v2::replay(&t, until)?))
                    }
                }
            }
        }
        ["memory", "history", path, ..] => {
            let options = opts(
                &args[3..],
                &["--address", "--space", "--length", "--capacity"],
            )?;
            let address = number(needed(&options, "--address")?)?;
            let length = size(&options, "--length", 1)?;
            let capacity = size(&options, "--capacity", 1024)?;
            match Document::load(path)? {
                Document::V1(t) => {
                    if length != 1 || options.contains_key("--space") {
                        return Err(invalid("scoped range history requires v2"));
                    }
                    Ok(json!(thanos_provenance::history(&t, address, capacity)?))
                }
                Document::V2(t) => Ok(json!(thanos_provenance::v2::history(
                    &t,
                    number(needed(&options, "--space")?)?,
                    address,
                    length,
                    capacity
                )?)),
            }
        }
        ["provenance", path, ..] => {
            let options = opts(&args[2..], &["--event", "--capacity"])?;
            let event = number(needed(&options, "--event")?)?;
            let capacity = size(&options, "--capacity", 1024)?;
            match Document::load(path)? {
                Document::V1(t) => Ok(json!(thanos_provenance::provenance(&t, event, capacity)?)),
                Document::V2(t) => Ok(json!(thanos_provenance::v2::provenance(
                    &t, event, capacity
                )?)),
            }
        }
        ["ghidra", "plan", path, ..] => {
            let options = opts(&args[3..], &["--output", "--register-map"])?;
            let mut mapping = BTreeMap::new();
            if let Some(spec) = options.get("--register-map") {
                for item in spec.split(',') {
                    let (a, b) = item
                        .split_once('=')
                        .ok_or_else(|| invalid("register mapping syntax: source=TARGET"))?;
                    if mapping.insert(a.to_string(), b.to_string()).is_some() {
                        return Err(invalid("duplicate source register mapping"));
                    }
                }
            }
            let mut bytes = Vec::new();
            use std::io::Read;
            std::fs::File::open(path)?
                .take(thanos_core::MAX_TRACE_BYTES + 1)
                .read_to_end(&mut bytes)?;
            let plan = thanos_ghidra::make_plan(&bytes, mapping)?;
            thanos_ghidra::save_plan(&plan, Path::new(needed(&options, "--output")?))?;
            Ok(
                json!({"plan_version":plan.plan_version,"frames":plan.frames.len(),"source_sha256":plan.source_sha256,"layout_only":true,"rmi_export_performed":false}),
            )
        }
        ["rr", "probe", ..] => {
            let options = opts(&args[2..], &["--rr"])?;
            Ok(json!(thanos_rr::probe(rr_path(&options))))
        }
        ["rr", "record-fixture", ..] => {
            let options = opts(&args[2..], &["--rr", "--output"])?;
            Ok(json!(thanos_rr::record_fixture(
                rr_path(&options),
                Path::new(needed(&options, "--output")?)
            )?))
        }
        ["rr", "replay-compare", recording, ..] => {
            let options = opts(&args[3..], &["--rr", "--output"])?;
            Ok(json!(thanos_rr::replay_compare(
                rr_path(&options),
                Path::new(recording),
                Path::new(needed(&options, "--output")?)
            )?))
        }
        ["rr", "verify", dir] => Ok(json!(thanos_rr::verify_recording(Path::new(dir))?)),
        _ => Err(invalid(HELP)),
    }
}
fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let structured = args.iter().any(|a| a == "--json");
    args.retain(|a| a != "--json");
    if args == ["--help"] || args == ["-h"] {
        println!("{HELP}");
        return;
    }
    match run(&args) {
        Ok(v) => println!(
            "{}",
            if structured {
                serde_json::to_string(&v)
            } else {
                serde_json::to_string_pretty(&v)
            }
            .expect("JSON value serialization")
        ),
        Err(e) => {
            let code = match e {
                Error::Integrity | Error::Version(_) => 3,
                Error::Divergence { .. } => 4,
                _ => 2,
            };
            if structured {
                println!("{}", json!({"error":e.to_string(),"exit_code":code}));
            } else {
                eprintln!("{e}");
            }
            std::process::exit(code);
        }
    }
}
