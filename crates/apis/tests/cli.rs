use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn serves_calls_on_the_socket_and_logs_the_caller() {
    let d = std::env::temp_dir().join(format!("apis-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("root/proc")).unwrap();
    std::fs::write(
        d.join("root/proc/meminfo"),
        "MemTotal: 4 kB\nMemAvailable: 2 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB\n",
    )
    .unwrap();
    let sock = d.join("apis.sock");
    let mut server = Command::new(env!("CARGO_BIN_EXE_apis"))
        .args(["serve", "--socket"])
        .arg(&sock)
        .arg("--root")
        .arg(d.join("root"))
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !sock.exists() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    // any local user may connect; each method decides what the caller may do
    let mode = std::fs::metadata(&sock).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o666);

    let out = Command::new(env!("CARGO_BIN_EXE_apis"))
        .args(["call", "memory.stats", "--socket"])
        .arg(&sock)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["available"], 2048);

    let bad = Command::new(env!("CARGO_BIN_EXE_apis"))
        .args(["call", "power.reboot", "--socket"])
        .arg(&sock)
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("-32601"));

    server.kill().unwrap();
    let log = server.wait_with_output().unwrap();
    let log = String::from_utf8_lossy(&log.stderr);
    let uid = unsafe { libc::getuid() };
    assert!(log.contains(&format!("uid={uid} ")), "{log}");
    assert!(log.contains("method=memory.stats"), "{log}");
}

#[test]
fn unknown_command_is_a_usage_error() {
    let out = Command::new(env!("CARGO_BIN_EXE_apis"))
        .arg("dance")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
