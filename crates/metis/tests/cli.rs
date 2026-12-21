use std::process::Command;

#[test]
fn tune_benchmarks_athena_and_writes_the_best_thread_count() {
    let d = std::env::temp_dir().join(format!("metis-cli-{}", std::process::id()));
    std::fs::create_dir_all(d.join("models/qwen3.5-0.8b")).unwrap();
    std::fs::write(d.join("models/qwen3.5-0.8b/Qwen3.5-0.8B-Q4_0.gguf"), "gguf").unwrap();
    let bench = d.join("llama-bench");
    std::fs::write(
        &bench,
        format!(
            "#!/bin/sh\necho \"$@\" >'{}'\ncat <<'J'\n{}\nJ\n",
            d.join("args").display(),
            r#"[{"n_threads": 6, "n_prompt": 128, "n_gen": 0, "avg_ts": 45.7},
 {"n_threads": 6, "n_prompt": 0, "n_gen": 64, "avg_ts": 12.3},
 {"n_threads": 7, "n_prompt": 128, "n_gen": 0, "avg_ts": 51.0},
 {"n_threads": 7, "n_prompt": 0, "n_gen": 64, "avg_ts": 12.5}]"#
        ),
    )
    .unwrap();
    let conf = d.join("athena.conf");
    let o = Command::new(env!("CARGO_BIN_EXE_metis"))
        // through sh: exec'ing a file just written fails with ETXTBSY while parallel tests fork
        .args(["tune", "--bench"])
        .arg(format!("sh {}", bench.display()))
        .arg("--models")
        .arg(d.join("models"))
        .arg("--conf")
        .arg(&conf)
        .arg("--no-restart")
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success(), "{out}");
    assert!(out.contains("7 threads"), "{out}");
    let c = std::fs::read_to_string(&conf).unwrap();
    assert!(c.lines().any(|l| l == "THREADS=7"), "{c}");
    let args = std::fs::read_to_string(d.join("args")).unwrap();
    // the same settings Athena serves with: flash attention and a q8_0 KV cache
    for a in [
        "-t 4,",
        "-fa 1",
        "-ctk q8_0",
        "-ctv q8_0",
        "-o json",
        "Qwen3.5-0.8B-Q4_0.gguf",
    ] {
        assert!(args.contains(a), "{a} missing from: {args}");
    }
}

#[test]
fn refuses_unknown_commands() {
    let o = Command::new(env!("CARGO_BIN_EXE_metis"))
        .arg("bogus")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}
