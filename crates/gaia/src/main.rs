//! `gaia name`: asks the owner on Ra what the assistant is called, saves it for Thoth and restarts
//! Thoth so the wake phrase follows the new name.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: gaia name   ask for the assistant's name on Ra";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["name"] => match name() {
            Ok(n) => {
                println!("gaia: the assistant is called {n}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("gaia: {e}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn name() -> Result<String, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME is not set")?;
    let conf_path = thoth::owner_conf(&home);
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let owner = read(&conf_path);
    let current = thoth::Config::parse(&format!("{}\n{owner}", read("/etc/pantheon/thoth.conf")));
    // the keyword model spells the wake phrase; without it any name of the right length goes
    let pieces = std::fs::read(format!("{}/wake/bpe.model", current.models))
        .ok()
        .and_then(|m| thoth::bpe_pieces(&m));

    let socket = std::env::var("RA_SOCKET").unwrap_or_else(|_| "/run/ra/ra.sock".into());
    let mut ra = UnixStream::connect(&socket).map_err(|e| format!("{socket}: {e}"))?;
    for line in gaia::card(&current.name) {
        writeln!(ra, "{line}").map_err(|e| e.to_string())?;
    }
    let lines = BufReader::new(ra.try_clone().map_err(|e| e.to_string())?).lines();
    for line in lines {
        let line = line.map_err(|e| e.to_string())?;
        let Some(typed) = gaia::saved(&line) else {
            if line.contains("\"error\"") {
                return Err(format!("Ra: {line}"));
            }
            continue;
        };
        match gaia::check(&typed, pieces.as_deref()) {
            Err(why) => writeln!(ra, "{}", gaia::error(&why)).map_err(|e| e.to_string())?,
            Ok(n) => {
                if let Some(dir) = std::path::Path::new(&conf_path).parent() {
                    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                }
                std::fs::write(&conf_path, gaia::set_name(&owner, &n))
                    .map_err(|e| format!("{conf_path}: {e}"))?;
                let restarted = Command::new("systemctl")
                    .args(["--user", "restart", "pantheon-thoth"])
                    .status()
                    .is_ok_and(|s| s.success());
                if !restarted {
                    eprintln!("gaia: Thoth did not restart; the name applies at its next start");
                }
                return Ok(n);
            }
        }
    }
    Err("Ra closed the connection".into())
}
