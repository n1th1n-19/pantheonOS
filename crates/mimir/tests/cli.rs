use std::process::{Command, Output};

fn mimir(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mimir"))
        .args(args)
        .output()
        .expect("mimir runs")
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn meminfo(kb: u64) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("mimir-meminfo-{}-{kb}", std::process::id()));
    std::fs::write(&p, format!("MemTotal: 3791004 kB\nMemAvailable: {kb} kB\n")).unwrap();
    p
}

#[test]
fn list_shows_every_model_with_its_license() {
    let o = mimir(&["list"]);
    assert!(o.status.success());
    let t = text(&o);
    assert!(
        t.contains("qwen3.5-2b") && t.contains("granite-4.2-3b") && t.contains("apache-2.0"),
        "{t}"
    );
}

#[test]
fn check_says_fits_and_exits_0_with_enough_memory() {
    let m = meminfo(3_000_000);
    let o = mimir(&["check", "qwen3.5-2b", "--meminfo", m.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("fits"));
}

#[test]
fn check_refuses_with_a_reason_and_exits_1_without_enough_memory() {
    let m = meminfo(1_500_000);
    let o = mimir(&["check", "granite-4.2-3b", "--meminfo", m.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    let t = text(&o);
    assert!(t.contains("does not fit") && t.contains("MiB"), "{t}");
}

#[test]
fn a_bigger_context_needs_more_memory() {
    let m = meminfo(2_600_000);
    let small = mimir(&[
        "check",
        "granite-4.2-3b",
        "--ctx",
        "1024",
        "--meminfo",
        m.to_str().unwrap(),
    ]);
    let big = mimir(&[
        "check",
        "granite-4.2-3b",
        "--ctx",
        "32768",
        "--meminfo",
        m.to_str().unwrap(),
    ]);
    assert_eq!(small.status.code(), Some(0), "{}", text(&small));
    assert_eq!(big.status.code(), Some(1), "{}", text(&big));
}

#[test]
fn url_is_pinned_to_the_catalog_commit() {
    let o = mimir(&["url", "qwen3.5-2b"]);
    assert!(o.status.success());
    assert_eq!(
        String::from_utf8_lossy(&o.stdout).trim(),
        "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/f6d5376be1edb4d416d56da11e5397a961aca8ae/Qwen3.5-2B-Q4_0.gguf"
    );
}

#[test]
fn verify_rejects_a_wrong_file() {
    let p = std::env::temp_dir().join(format!("mimir-wrong-{}", std::process::id()));
    std::fs::write(&p, b"not a model").unwrap();
    let o = mimir(&["verify", "qwen3.5-2b", p.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
}

#[test]
fn unknown_model_and_bad_usage_exit_2() {
    assert_eq!(mimir(&["check", "no-such-model"]).status.code(), Some(2));
    assert_eq!(mimir(&["frobnicate"]).status.code(), Some(2));
    assert_eq!(
        mimir(&["check", "qwen3.5-2b", "--cache", "q3"])
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn pull_refuses_an_unknown_model_without_downloading() {
    let o = mimir(&["pull", "no-such-model", "--dir", "/nonexistent"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("mimir pull <id> [--dir DIR]"));
}

#[test]
fn list_shows_the_voice_models_with_their_job_and_license() {
    let t = text(&mimir(&["list"]));
    let line = t.lines().find(|l| l.starts_with("moonshine-tiny-en"));
    let line = line.unwrap_or_else(|| panic!("{t}"));
    assert!(line.contains("stt") && line.contains("mit"), "{line}");
    assert!(
        t.lines()
            .any(|l| l.starts_with("piper-libritts-r-medium") && l.contains("cc-by-4.0"))
    );
}

#[test]
fn url_works_for_voice_models() {
    let o = mimir(&["url", "silero-vad-v5"]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).trim().ends_with("/asr-models/silero_vad_v5.onnx"));
}
