//! `horus`: list the phone's cameras and take upright photos.

use horus::{Config, Facing, take_photo};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "usage:
  horus list [--config PATH]
  horus photo [--camera ID] [--out FILE] [--config PATH]";

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("horus: {msg}\n{USAGE}");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
    };
    let path = flag("--config").map_or("/etc/pantheon/horus.toml", String::as_str);
    let config = match std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|t| Config::parse(&t))
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("horus: {path}: {e}");
            return ExitCode::from(1);
        }
    };

    match args.first().map(String::as_str) {
        Some("list") => {
            for c in &config.cameras {
                let facing = match c.facing {
                    Facing::Back => "back",
                    Facing::Front => "front",
                };
                println!("{:<3} {:<6} rotation {}", c.id, facing, c.rotation);
            }
            ExitCode::SUCCESS
        }
        Some("photo") => {
            let id = match flag("--camera").map(|s| s.parse::<u32>()) {
                None => config.cameras.first().map(|c| c.id).unwrap_or(0),
                Some(Ok(id)) => id,
                Some(Err(_)) => return usage_error("--camera needs a number"),
            };
            let Some(cam) = config.camera(id) else {
                return usage_error(&format!("no camera {id} (see horus list)"));
            };
            let out = flag("--out").map(PathBuf::from).unwrap_or_else(|| {
                let secs = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                PathBuf::from(format!("horus-{secs}.jpg"))
            });
            match take_photo(&config, cam, &out) {
                Ok(()) => {
                    println!("{}", out.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("horus: {e}");
                    ExitCode::from(1)
                }
            }
        }
        _ => usage_error("unknown command"),
    }
}
