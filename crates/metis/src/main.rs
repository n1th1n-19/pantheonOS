//! `metis tune`: measures Athena's speed at each thread count on this phone, under its normal
//! load, and writes the best count to /etc/pantheon/athena.conf.

use metis::{best_threads, conf, parse_bench};
use mimir::Catalog;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "usage:
  metis tune [--model ID] [--models DIR] [--conf FILE] [--bench COMMAND] [--no-restart]";

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("metis: {msg}\n{USAGE}");
    ExitCode::from(2)
}

/// The first chat model from the catalog that is downloaded, smallest first: the benchmark
/// measures the phone, and a small model keeps it short.
fn installed(models: &Path, wanted: Option<&str>) -> Option<(String, PathBuf)> {
    let mut chat: Vec<_> = Catalog::builtin()
        .models
        .into_iter()
        .filter(|m| wanted.is_none_or(|w| w == m.id))
        .collect();
    chat.sort_by_key(|m| m.bytes);
    chat.into_iter()
        .map(|m| (m.id.clone(), models.join(&m.id).join(&m.file)))
        .find(|(_, p)| p.exists())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("tune") {
        return usage_error("unknown command");
    }
    let mut model = None;
    let mut models = "/userdata/pantheon/models".to_string();
    let mut conf_path = "/etc/pantheon/athena.conf".to_string();
    let mut bench = "/usr/lib/pantheon/athena/llama-bench".to_string();
    let mut restart = true;
    let mut rest = args[1..].iter();
    while let Some(flag) = rest.next() {
        if flag == "--no-restart" {
            restart = false;
            continue;
        }
        let Some(v) = rest.next() else {
            return usage_error(&format!("{flag} needs a value"));
        };
        match flag.as_str() {
            "--model" => model = Some(v.clone()),
            "--models" => models = v.clone(),
            "--conf" => conf_path = v.clone(),
            "--bench" => bench = v.clone(),
            _ => return usage_error(&format!("bad option {flag}")),
        }
    }
    let Some((id, file)) = installed(Path::new(&models), model.as_deref()) else {
        eprintln!("metis: no catalog model downloaded in {models}; try mimir pull qwen3.5-0.8b");
        return ExitCode::from(1);
    };
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get() as u32);
    let threads: Vec<String> = (cores.min(4)..=cores).map(|t| t.to_string()).collect();
    let mut cmd = bench.split_whitespace();
    let program = cmd.next().unwrap_or_default();
    println!(
        "metis: measuring {id} at {} threads, a few minutes",
        threads.join(", ")
    );
    // the settings pantheon-athena.service serves with
    let out = Command::new(program)
        .args(cmd)
        .arg("-m")
        .arg(&file)
        .args(["-t", &threads.join(",")])
        .args(["-fa", "1", "-ctk", "q8_0", "-ctv", "q8_0"])
        .args(["-p", "128", "-n", "64", "-r", "3", "-o", "json"])
        .output();
    let out = match out {
        Ok(o) if o.status.success() => o,
        Ok(o) => {
            eprintln!(
                "metis: llama-bench failed: {}",
                String::from_utf8_lossy(&o.stderr).trim()
            );
            return ExitCode::from(1);
        }
        Err(e) => {
            eprintln!("metis: {program}: {e}");
            return ExitCode::from(1);
        }
    };
    let runs = match parse_bench(&String::from_utf8_lossy(&out.stdout)) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("metis: cannot read llama-bench output: {e}");
            return ExitCode::from(1);
        }
    };
    let Some(best) = best_threads(&runs) else {
        eprintln!("metis: llama-bench gave no results");
        return ExitCode::from(1);
    };
    let text = conf(best, &runs, &id);
    print!("{text}");
    if let Err(e) = std::fs::write(&conf_path, &text) {
        eprintln!("metis: cannot write {conf_path}: {e}");
        return ExitCode::from(1);
    }
    println!("metis: Athena will use {best} threads ({conf_path})");
    let restarted = restart
        && Command::new("systemctl")
            .args(["try-restart", "pantheon-athena.service"])
            .status()
            .is_ok_and(|s| s.success());
    if !restarted {
        println!("metis: restart pantheon-athena.service to use it");
    }
    ExitCode::SUCCESS
}
