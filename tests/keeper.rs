//! The command can kill the sampling process (its parent) to act like the kernel does.

use std::path::PathBuf;
use std::process::Command;

fn run(name: &str, script: &str) -> (Option<i32>, serde_json::Value) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let st = Command::new(env!("CARGO_BIN_EXE_whykilled")).args(["sh", "-c", script]).current_dir(&dir).status().unwrap();
    let json = std::fs::read_to_string(dir.join("whykilled-report.json")).unwrap();
    (st.code(), serde_json::from_str(&json).unwrap())
}

#[test]
fn the_exit_code_passes_through() {
    let (code, report) = run("plain", "exit 5");
    assert_eq!(code, Some(5));
    assert!(report.get("sampler_killed").is_none());
}

#[test]
fn a_killed_sampler_still_gives_a_report_and_the_exit_code() {
    let (code, report) = run("survives", "kill -9 $PPID; sleep 0.3; exit 3");
    assert_eq!(code, Some(3));
    assert_eq!(report["sampler_killed"], true);
    assert_eq!(report["verdict"], "ok");
}

#[test]
fn a_killed_sampler_and_command_blame_nobody_without_proof() {
    let (code, report) = run("both", "kill -9 $PPID; sleep 0.3; kill -9 $$");
    assert_eq!(code, Some(137));
    assert_eq!(report["verdict"], "unknown");
    assert!(report["culprit"].is_null());
}
