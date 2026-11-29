//! Experimental native rr recording adapter, restricted to our original fixture.
//! A successful record is not an end-to-end replay capability certification.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use thanos_core::{invalid, Result};
use thanos_trace::sha256;
const MAX_NATIVE_BYTES: u64 = 128 * 1024 * 1024;
const MAX_FILES: usize = 4096;
pub const MESSAGE: &str = "AB\n";
#[derive(Debug, Serialize)]
pub struct Probe {
    pub implemented: bool,
    pub host_supported: bool,
    pub rr_available: bool,
    pub rr_version: Option<String>,
    pub recording_e2e_passed: bool,
    pub reason: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub manifest_version: u32,
    pub backend: String,
    pub rr_version: String,
    pub host_os: String,
    pub host_arch: String,
    pub fixture_sha256: String,
    pub record_argv: Vec<String>,
    pub record_exit_code: i32,
    pub native_files: Vec<Artifact>,
    pub stdout_sha256: String,
    pub coverage: String,
    pub replay_validated: bool,
}
/// Original x86-64 Linux ELF: write a fixed message, then exit(0). No external binary.
pub fn fixture_elf() -> Vec<u8> {
    // Write 0x41, 0x42 and newline to one stack byte and emit each observed value.
    let code: [u8; 59] = [
        0x48, 0x83, 0xec, 8, 0xc6, 4, 0x24, 65, 0xb8, 1, 0, 0, 0, 0xbf, 1, 0, 0, 0, 0x48, 0x89,
        0xe6, 0xba, 1, 0, 0, 0, 0x0f, 5, 0xc6, 4, 0x24, 66, 0xb8, 1, 0, 0, 0, 0x0f, 5, 0xc6, 4,
        0x24, 10, 0xb8, 1, 0, 0, 0, 0x0f, 5, 0x31, 0xff, 0xb8, 60, 0, 0, 0, 0x0f, 5,
    ];
    let size = (120 + code.len()) as u64;
    let mut b = Vec::new();
    b.extend_from_slice(b"\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00");
    for v in [2u16, 62] {
        b.extend(v.to_le_bytes());
    }
    b.extend(1u32.to_le_bytes());
    for v in [0x400000u64 + 120, 64, 0] {
        b.extend(v.to_le_bytes());
    }
    b.extend(0u32.to_le_bytes());
    for v in [64u16, 56, 1, 0, 0, 0] {
        b.extend(v.to_le_bytes());
    }
    b.extend(1u32.to_le_bytes());
    b.extend(5u32.to_le_bytes());
    for v in [0u64, 0x400000, 0x400000, size, size, 4096] {
        b.extend(v.to_le_bytes());
    }
    b.extend(code);
    b
}
fn run(
    mut command: Command,
    root: &Path,
    label: &str,
    seconds: u64,
) -> Result<(i32, Vec<u8>, Vec<u8>)> {
    let stdout = root.join(format!("{label}.stdout"));
    let stderr = root.join(format!("{label}.stderr"));
    command
        .stdout(Stdio::from(File::create(&stdout)?))
        .stderr(Stdio::from(File::create(&stderr)?))
        .stdin(Stdio::null());
    // GNU timeout supervises the rr/tracee process group; no shell interpolation.
    let mut child = command.spawn()?;
    let deadline = Instant::now() + Duration::from_secs(seconds + 5);
    let code = loop {
        if let Some(s) = child.try_wait()? {
            break s.code().unwrap_or(-1);
        }
        if Instant::now() > deadline {
            child.kill()?;
            child.wait()?;
            return Err(invalid("rr supervisor timeout"));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    fn bounded(path: &Path) -> Result<Vec<u8>> {
        let mut b = Vec::new();
        File::open(path)?
            .take(1024 * 1024 + 1)
            .read_to_end(&mut b)?;
        if b.len() > 1024 * 1024 {
            return Err(invalid("rr output limit exceeded"));
        }
        Ok(b)
    }
    Ok((code, bounded(&stdout)?, bounded(&stderr)?))
}
pub fn probe(rr: &Path) -> Probe {
    let supported = cfg!(all(target_os = "linux", target_arch = "x86_64"));
    let version = if supported {
        Command::new("/usr/bin/timeout")
            .args(["--kill-after=1s", "3s"])
            .arg(rr)
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    } else {
        None
    };
    Probe{implemented:true,host_supported:supported,rr_available:version.is_some(),rr_version:version,recording_e2e_passed:false,reason:if !supported {"fixture recorder requires Linux x86_64"} else {"availability is not proof of PMU/ptrace permissions or successful recording; run record-fixture"}.into()}
}
fn collect(root: &Path, path: &Path, files: &mut Vec<Artifact>, total: &mut u64) -> Result<()> {
    if fs::symlink_metadata(path)?.file_type().is_symlink() || !path.is_dir() {
        return Err(invalid("native root must be a real directory"));
    }
    if path
        .strip_prefix(root)
        .map_err(|_| invalid("native path escape"))?
        .components()
        .count()
        > 16
    {
        return Err(invalid("native directory depth limit exceeded"));
    }
    let mut entries = fs::read_dir(path)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let kind = e.file_type()?;
        if kind.is_symlink() {
            return Err(invalid("native trace contains symlink; pack/copy required"));
        }
        if kind.is_dir() {
            collect(root, &e.path(), files, total)?;
            continue;
        }
        if !kind.is_file() {
            return Err(invalid("unsupported native trace file type"));
        }
        if files.len() >= MAX_FILES {
            return Err(invalid("native file limit exceeded"));
        }
        let n = e.metadata()?.len();
        *total = total
            .checked_add(n)
            .ok_or_else(|| invalid("native size overflow"))?;
        if *total > MAX_NATIVE_BYTES {
            return Err(invalid("native artifact size limit exceeded"));
        }
        let b = fs::read(e.path())?;
        let relative = e
            .path()
            .strip_prefix(root)
            .map_err(|_| invalid("artifact path escape"))?
            .to_str()
            .ok_or_else(|| invalid("non UTF-8 artifact path"))?
            .replace('\\', "/");
        files.push(Artifact {
            path: relative,
            bytes: n,
            sha256: sha256(&b),
        });
    }
    Ok(())
}
/// Output must be a new directory. Failed recordings retain diagnostics but no success manifest.
pub fn record_fixture(rr: &Path, output: &Path) -> Result<Manifest> {
    let p = probe(rr);
    if !p.host_supported || !p.rr_available {
        return Err(invalid(p.reason));
    }
    let rr = fs::canonicalize(rr)?;
    // Require a bounded supervisor installed by the host; absence is an explicit error.
    let timeout = Path::new("/usr/bin/timeout");
    if !timeout.is_file() {
        return Err(invalid("GNU timeout is required"));
    }
    fs::create_dir(output)?;
    let output = fs::canonicalize(output)?;
    let fixture = output.join("fixture.elf");
    let bytes = fixture_elf();
    File::create(&fixture)?.write_all(&bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&fixture, fs::Permissions::from_mode(0o700))?;
    }
    let native = output.join("native");
    let args = vec![
        "record".to_string(),
        "-n".into(),
        "-o".into(),
        native.to_string_lossy().into_owned(),
        fixture.to_string_lossy().into_owned(),
    ];
    let mut command = Command::new(timeout);
    command
        .args(["--signal=TERM", "--kill-after=2s", "30s"])
        .arg(&rr)
        .args(&args);
    let (code, stdout, stderr) = run(command, &output, "record", 30)?;
    if code != 0 {
        return Err(invalid(format!(
            "rr record failed with code {code}: {}",
            String::from_utf8_lossy(&stderr)
                .chars()
                .take(2000)
                .collect::<String>()
        )));
    }
    if stdout != MESSAGE.as_bytes() {
        return Err(invalid("recorded fixture output mismatch"));
    }
    // Copy mmapped dependencies into native trace before declaring a durable recording.
    let mut pack = Command::new(timeout);
    pack.args(["--signal=TERM", "--kill-after=2s", "30s"])
        .arg(&rr)
        .arg("pack")
        .arg(&native);
    let (pack_code, _, err) = run(pack, &output, "pack", 30)?;
    if pack_code != 0 {
        return Err(invalid(format!(
            "rr pack failed: {}",
            String::from_utf8_lossy(&err)
        )));
    }
    let mut files = Vec::new();
    collect(&native, &native, &mut files, &mut 0)?;
    if files.is_empty() {
        return Err(invalid("rr produced no native artifacts"));
    }
    let manifest = Manifest {
        manifest_version: 1,
        backend: "rr".into(),
        rr_version: p.rr_version.unwrap_or_default(),
        host_os: std::env::consts::OS.into(),
        host_arch: std::env::consts::ARCH.into(),
        fixture_sha256: sha256(&bytes),
        record_argv: args,
        record_exit_code: code,
        native_files: files,
        stdout_sha256: sha256(&stdout),
        coverage: "native rr recording; no exhaustive instruction/memory-write export".into(),
        replay_validated: false,
    };
    let b = serde_json::to_vec_pretty(&manifest).map_err(|e| invalid(e.to_string()))?;
    let pending = output.join("manifest.pending");
    let mut pending_file = File::create(&pending)?;
    pending_file.write_all(&b)?;
    pending_file.sync_all()?;
    fs::rename(pending, output.join("manifest.json"))?;
    Ok(manifest)
}
pub fn verify_recording(output: &Path) -> Result<Manifest> {
    let path = output.join("manifest.json");
    if !fs::symlink_metadata(&path)?.is_file() || fs::metadata(&path)?.len() > 1024 * 1024 {
        return Err(invalid("manifest size limit"));
    }
    fn exact_regular(path: &Path, length: u64) -> Result<Vec<u8>> {
        let meta = fs::symlink_metadata(path)?;
        if !meta.is_file() || meta.len() != length {
            return Err(invalid("unexpected native evidence file type or length"));
        }
        Ok(fs::read(path)?)
    }
    let manifest: Manifest =
        serde_json::from_slice(&fs::read(path)?).map_err(|e| invalid(e.to_string()))?;
    if manifest.manifest_version != 1
        || manifest.backend != "rr"
        || manifest.record_exit_code != 0
        || manifest.replay_validated
        || manifest.native_files.is_empty()
        || manifest.rr_version.is_empty()
        || manifest.host_os != "linux"
        || manifest.host_arch != "x86_64"
    {
        return Err(invalid("unsupported recording manifest"));
    }
    if sha256(&exact_regular(
        &output.join("fixture.elf"),
        fixture_elf().len() as u64,
    )?) != manifest.fixture_sha256
        || manifest.fixture_sha256 != sha256(&fixture_elf())
    {
        return Err(invalid("fixture hash mismatch"));
    }
    let mut actual = Vec::new();
    collect(
        &output.join("native"),
        &output.join("native"),
        &mut actual,
        &mut 0,
    )?;
    if serde_json::to_vec(&actual).map_err(|e| invalid(e.to_string()))?
        != serde_json::to_vec(&manifest.native_files).map_err(|e| invalid(e.to_string()))?
    {
        return Err(invalid("native artifact integrity mismatch"));
    }
    if sha256(&exact_regular(
        &output.join("record.stdout"),
        MESSAGE.len() as u64,
    )?) != manifest.stdout_sha256
        || manifest.stdout_sha256 != sha256(MESSAGE.as_bytes())
    {
        return Err(invalid("record stdout integrity mismatch"));
    }
    Ok(manifest)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub backend_exit_code: i32,
    pub stdout_sha256: String,
    pub stdout_bytes: usize,
    pub stderr_sha256: String,
}
#[derive(Debug, Serialize)]
pub struct Comparison {
    pub comparison_version: u32,
    pub recording_manifest_sha256: String,
    pub rr_version: String,
    pub observations: Vec<Observation>,
    pub equivalent: bool,
    pub compared_fields: Vec<String>,
    pub memory_register_equivalence_verified: bool,
}
/// Pure comparison of collected observations, not evidence that a replay ran.
pub fn observations_equivalent(a: &Observation, b: &Observation) -> bool {
    a.backend_exit_code == 0
        && b.backend_exit_code == 0
        && a.stdout_sha256 == b.stdout_sha256
        && a.stdout_bytes == b.stdout_bytes
}
fn copy_native(source: &Path, destination: &Path, files: &[Artifact]) -> Result<()> {
    fs::create_dir(destination)?;
    for file in files {
        let relative = Path::new(&file.path);
        if relative.is_absolute()
            || relative
                .components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            return Err(invalid("unsafe native artifact path"));
        }
        let to = destination.join(relative);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source.join(relative), to)?;
    }
    Ok(())
}
/// Two independent rr processes, isolated native-trace copies, and immutable source checks.
/// Restricted to recordings of our original fixture. Does not claim memory/register equality.
pub fn replay_compare(rr: &Path, recording: &Path, output: &Path) -> Result<Comparison> {
    let manifest = verify_recording(recording)?;
    let p = probe(rr);
    if !p.host_supported || !p.rr_available {
        return Err(invalid(p.reason));
    }
    let version = p.rr_version.ok_or_else(|| invalid("missing rr version"))?;
    if version != manifest.rr_version {
        return Err(invalid("record/replay rr version mismatch"));
    }
    let rr = fs::canonicalize(rr)?;
    let recording = fs::canonicalize(recording)?;
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = output
        .file_name()
        .ok_or_else(|| invalid("invalid replay output path"))?;
    let prospective = fs::canonicalize(parent)?.join(name);
    if prospective.starts_with(&recording) {
        return Err(invalid(
            "replay output must be outside the immutable recording",
        ));
    }
    fs::create_dir(&prospective)?;
    let output = fs::canonicalize(&prospective)?;
    let manifest_hash = sha256(&fs::read(recording.join("manifest.json"))?);
    let mut observations = Vec::new();
    for number in 1..=2 {
        verify_recording(&recording)?;
        if sha256(&fs::read(recording.join("manifest.json"))?) != manifest_hash {
            return Err(invalid("recording manifest changed"));
        }
        let root = output.join(format!("replay-{number}"));
        fs::create_dir(&root)?;
        let native = root.join("native");
        copy_native(&recording.join("native"), &native, &manifest.native_files)?;
        let mut copied = Vec::new();
        collect(&native, &native, &mut copied, &mut 0)?;
        if serde_json::to_vec(&copied).map_err(|e| invalid(e.to_string()))?
            != serde_json::to_vec(&manifest.native_files).map_err(|e| invalid(e.to_string()))?
        {
            return Err(invalid("replay copy integrity mismatch"));
        }
        let mut command = Command::new("/usr/bin/timeout");
        command
            .args(["--signal=TERM", "--kill-after=2s", "30s"])
            .arg(&rr)
            .args(["replay", "-a"])
            .arg(&native)
            .current_dir(&root);
        let (code, stdout, stderr) = run(command, &root, "replay", 30)?;
        let observation = Observation {
            backend_exit_code: code,
            stdout_sha256: sha256(&stdout),
            stdout_bytes: stdout.len(),
            stderr_sha256: sha256(&stderr),
        };
        let evidence =
            serde_json::to_vec_pretty(&observation).map_err(|e| invalid(e.to_string()))?;
        fs::write(root.join("observation.json"), evidence)?;
        if code != 0 {
            return Err(invalid(format!(
                "native replay {number} failed with code {code}: {}",
                String::from_utf8_lossy(&stderr)
                    .chars()
                    .take(2000)
                    .collect::<String>()
            )));
        }
        if stdout != MESSAGE.as_bytes() {
            return Err(invalid(format!(
                "native replay {number}: fixture stdout divergence"
            )));
        }
        observations.push(observation);
        verify_recording(&recording)?;
        if sha256(&fs::read(recording.join("manifest.json"))?) != manifest_hash {
            return Err(invalid("recording manifest changed during replay"));
        }
    }
    let equivalent = observations_equivalent(&observations[0], &observations[1]);
    if !equivalent {
        return Err(invalid("independent native replay observations diverged"));
    }
    let report = Comparison {
        comparison_version: 1,
        recording_manifest_sha256: manifest_hash,
        rr_version: version,
        observations,
        equivalent,
        compared_fields: vec![
            "backend_exit_code".into(),
            "fixture_stdout_bytes_and_sha256".into(),
        ],
        memory_register_equivalence_verified: false,
    };
    let bytes = serde_json::to_vec_pretty(&report).map_err(|e| invalid(e.to_string()))?;
    let pending = output.join("comparison.pending");
    let mut file = File::create(&pending)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    fs::rename(pending, output.join("comparison.json"))?;
    Ok(report)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_fixture_has_expected_elf_layout() {
        let b = fixture_elf();
        assert_eq!(&b[..4], b"\x7fELF");
        assert_eq!(b.len(), 120 + 59);
        assert!(b.windows(4).any(|w| w == [0xc6, 4, 0x24, 65]));
        assert!(b.windows(4).any(|w| w == [0xc6, 4, 0x24, 66]));
        assert_eq!(u64::from_le_bytes(b[24..32].try_into().unwrap()), 0x400078);
    }
    #[test]
    fn unavailable_rr_is_not_success() {
        let p = probe(Path::new("/nonexistent-thanos-rr"));
        assert!(!p.rr_available);
        assert!(!p.recording_e2e_passed);
    }
    #[test]
    fn comparison_is_limited_to_declared_observations() {
        let a = Observation {
            backend_exit_code: 0,
            stdout_sha256: sha256(b"AB\n"),
            stdout_bytes: 3,
            stderr_sha256: sha256(b"diagnostic A"),
        };
        let mut b = a.clone();
        b.stderr_sha256 = sha256(b"diagnostic B");
        assert!(observations_equivalent(&a, &b));
        b.stdout_sha256 = sha256(b"AC\n");
        assert!(!observations_equivalent(&a, &b));
        b = a.clone();
        b.backend_exit_code = 1;
        assert!(!observations_equivalent(&a, &b));
    }
    #[test]
    fn absent_recording_cannot_start_or_certify_replay() {
        assert!(replay_compare(
            Path::new("/nonexistent-rr"),
            Path::new("/nonexistent-recording"),
            Path::new("/nonexistent-replay-output")
        )
        .is_err());
    }
}
