//! `mimir`: list catalog models, check whether one fits in memory, download and verify files.

use mimir::{Cache, Catalog, DOWNLOADER, check_fit, mem_available, pull, pull_voice, verify_file};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage:
  mimir list
  mimir check <id> [--ctx N] [--cache q8_0|f16] [--meminfo PATH]
  mimir url <id>
  mimir verify <id> <file>
  mimir pull <id> [--dir DIR]";

/// Where Athena's router looks for models (pantheon-athena.service).
const MODELS_DIR: &str = "/userdata/pantheon/models";
/// Where Thoth reads its speech models (pantheon-thoth.service).
const VOICE_DIR: &str = "/userdata/pantheon/voice";

fn mib(bytes: u64) -> u64 {
    bytes >> 20
}

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("mimir: {msg}\n{USAGE}");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let catalog = Catalog::builtin();
    let model = |id: &str| catalog.get(id);

    match args.first().map(String::as_str) {
        Some("list") => {
            for m in &catalog.models {
                println!(
                    "{:<24} {:<7} {:>6} MiB  {}",
                    m.id,
                    format!("{:?}", m.job).to_lowercase(),
                    mib(m.bytes),
                    m.license
                );
            }
            for v in &catalog.voices {
                println!(
                    "{:<24} {:<7} {:>6} MiB  {}",
                    v.id,
                    v.job.folder(),
                    mib(v.bytes),
                    v.license
                );
            }
            ExitCode::SUCCESS
        }
        Some("url") => {
            let id = args.get(1).map(String::as_str).unwrap_or_default();
            match (model(id), catalog.voice(id)) {
                (Some(m), _) => println!("{}", m.url()),
                (None, Some(v)) => println!("{}", v.url),
                (None, None) => return usage_error("unknown model"),
            }
            ExitCode::SUCCESS
        }
        Some("verify") => {
            let (Some(m), Some(file)) = (args.get(1).and_then(|id| model(id)), args.get(2)) else {
                return usage_error("verify needs a known model id and a file");
            };
            match verify_file(Path::new(file), &m.sha256) {
                Ok(true) => {
                    println!("{file}: OK ({})", m.id);
                    ExitCode::SUCCESS
                }
                Ok(false) => {
                    eprintln!("mimir: {file} does not match the catalog hash for {}", m.id);
                    ExitCode::from(1)
                }
                Err(e) => {
                    eprintln!("mimir: cannot read {file}: {e}");
                    ExitCode::from(1)
                }
            }
        }
        Some("pull") if args.get(1).and_then(|id| catalog.voice(id)).is_some() => {
            let v = catalog.voice(&args[1]).expect("checked by the guard");
            let dir = match args.get(2..).unwrap_or_default() {
                [] => VOICE_DIR,
                [flag, d] if flag == "--dir" => d.as_str(),
                _ => return usage_error("bad option"),
            };
            println!("{}: {} MiB, license {}", v.id, mib(v.bytes), v.license);
            let downloader: Vec<String> = DOWNLOADER.iter().map(|s| s.to_string()).collect();
            match pull_voice(v, Path::new(dir), &downloader) {
                Ok(dest) => {
                    println!("{}: OK in {}", v.id, dest.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("mimir: {}: {e}", v.id);
                    ExitCode::from(1)
                }
            }
        }
        Some("pull") => {
            let Some(m) = args.get(1).and_then(|id| model(id)) else {
                return usage_error("unknown model");
            };
            let dir = match args.get(2..).unwrap_or_default() {
                [] => MODELS_DIR,
                [flag, d] if flag == "--dir" => d.as_str(),
                _ => return usage_error("bad option"),
            };
            println!("{}: {} MiB, license {}", m.id, mib(m.bytes), m.license);
            let downloader: Vec<String> = DOWNLOADER.iter().map(|s| s.to_string()).collect();
            match pull(m, Path::new(dir), &downloader) {
                Ok(dest) => {
                    println!("{}: OK in {}", m.id, dest.display());
                    // shortcut: Athena's router reads its models folder only at start, so restart it
                    // (unloading any loaded model); use a router reload API if llama.cpp adds one
                    let restarted = std::process::Command::new("systemctl")
                        .args(["try-restart", "pantheon-athena.service"])
                        .status()
                        .is_ok_and(|s| s.success());
                    if !restarted {
                        eprintln!(
                            "mimir: restart pantheon-athena.service for Athena to see {}",
                            m.id
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("mimir: {}: {e}", m.id);
                    ExitCode::from(1)
                }
            }
        }
        Some("check") => {
            let Some(m) = args.get(1).and_then(|id| model(id)) else {
                return usage_error("unknown model");
            };
            let mut ctx = m.default_ctx;
            let mut cache = Cache::Q8_0;
            let mut meminfo_path = "/proc/meminfo".to_string();
            let mut rest = args[2..].iter();
            while let Some(flag) = rest.next() {
                let value = rest.next();
                match (flag.as_str(), value) {
                    ("--ctx", Some(v)) => match v.parse() {
                        Ok(n) => ctx = n,
                        Err(_) => return usage_error("--ctx needs a number"),
                    },
                    ("--cache", Some(v)) if v == "q8_0" => cache = Cache::Q8_0,
                    ("--cache", Some(v)) if v == "f16" => cache = Cache::F16,
                    ("--meminfo", Some(v)) => meminfo_path = v.clone(),
                    _ => return usage_error(&format!("bad option {flag}")),
                }
            }
            let available = match std::fs::read_to_string(&meminfo_path)
                .ok()
                .as_deref()
                .and_then(mem_available)
            {
                Some(a) => a,
                None => {
                    eprintln!("mimir: cannot read MemAvailable from {meminfo_path}");
                    return ExitCode::from(1);
                }
            };
            let fit = check_fit(m, ctx, cache, available);
            if fit.fits {
                println!(
                    "{} fits: needs {} MiB, {} MiB available (context {ctx})",
                    m.id,
                    mib(fit.need),
                    mib(fit.available)
                );
                ExitCode::SUCCESS
            } else {
                println!(
                    "{} does not fit: needs {} MiB, only {} MiB available (context {ctx}); try a smaller model or context",
                    m.id,
                    mib(fit.need),
                    mib(fit.available)
                );
                ExitCode::from(1)
            }
        }
        _ => usage_error("unknown command"),
    }
}
