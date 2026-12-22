//! Replays every fuzz/repro/<target>-<name>.bin through the fuzz target logic.
//!
//! Each reproducer runs in a child process (this same test binary, filtered to
//! `replay_one`) so that aborts, stack overflows, OOM kills and hangs are
//! reported per file instead of taking the whole run down.
//!
//!   cargo test --manifest-path fuzz/regress/Cargo.toml              # all
//!   REPRO_FILTER=dwt cargo test --manifest-path fuzz/regress/Cargo.toml
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[path = "../../fuzz_targets/logic/check.rs"]
mod check;
#[path = "../../fuzz_targets/logic/common.rs"]
mod common;
#[path = "../../fuzz_targets/logic/decode.rs"]
mod decode;
#[path = "../../fuzz_targets/logic/encode.rs"]
mod encode;
#[path = "../../fuzz_targets/logic/inspect.rs"]
mod inspect;
#[path = "../../fuzz_targets/logic/decode_api.rs"]
mod decode_api;
#[path = "../../fuzz_targets/logic/encode_api.rs"]
mod encode_api;

const TIMEOUT: Duration = Duration::from_secs(60);

fn repro_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../repro")
}

fn run_file(path: &Path) {
    let data = std::fs::read(path).unwrap();
    let name = path.file_name().unwrap().to_string_lossy();
    if name.starts_with("decode_api-") {
        decode_api::run(&data)
    } else if name.starts_with("encode_api-") {
        encode_api::run(&data)
    } else if name.starts_with("decode-") {
        decode::run(&data)
    } else if name.starts_with("encode-") {
        encode::run(&data)
    } else if name.starts_with("inspect-") {
        inspect::run(&data)
    } else {
        panic!("unknown target prefix for {name}");
    }
}

/// Print the generated encode case: REPRO_DESCRIBE=path cargo test describe -- --nocapture
#[test]
fn describe() {
    if let Ok(p) = std::env::var("REPRO_DESCRIBE") {
        let data = std::fs::read(&p).unwrap();
        if p.contains("encode_api-") {
            println!("{}", encode_api::describe(&data));
        } else {
            println!("{}", encode::describe(&data));
        }
    }
}

/// Child-process entry point (no-op unless REPRO_ONE is set).
#[test]
fn replay_one() {
    if let Ok(p) = std::env::var("REPRO_ONE") {
        run_file(Path::new(&p));
    }
}

#[test]
fn all_repros_do_not_crash() {
    if std::env::var("REPRO_ONE").is_ok() {
        return;
    }
    let filter = std::env::var("REPRO_FILTER").unwrap_or_default();
    let mut files: Vec<_> = std::fs::read_dir(repro_dir())
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "bin"))
        .filter(|p| p.to_string_lossy().contains(&filter))
        .collect();
    files.sort();
    let exe = std::env::current_exe().unwrap();
    let mut failures = Vec::new();
    for f in &files {
        let start = Instant::now();
        let errlog = std::env::temp_dir().join(format!("fuzz-regress-{}.stderr", std::process::id()));
        let mut child = Command::new(&exe)
            .args(["replay_one", "--exact", "--nocapture", "--test-threads=1"])
            .env("REPRO_ONE", f)
            .stdout(Stdio::null())
            .stderr(Stdio::from(std::fs::File::create(&errlog).unwrap()))
            .spawn()
            .unwrap();
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() {
                break Some(s);
            }
            if start.elapsed() > TIMEOUT {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        match status {
            Some(s) if s.success() => println!("ok    {name} ({:?})", start.elapsed()),
            Some(s) => {
                let err = String::from_utf8_lossy(&std::fs::read(&errlog).unwrap_or_default()).into_owned();
                let msg = err
                    .lines()
                    .skip_while(|l| !l.contains("panicked at"))
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" | ");
                println!("FAIL  {name}: {s} {msg}");
                failures.push(name);
            }
            None => {
                println!("FAIL  {name}: timeout after {TIMEOUT:?}");
                failures.push(name);
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} reproducers still crash: {failures:?}",
        failures.len(),
        files.len()
    );
}
