//! Gaia's steps on Ra: the time zone, then what the assistant is called, how it sounds and how
//! long its answers are. Assistant settings go to Thoth, which restarts so they apply.

use std::io::{BufRead, BufReader, Lines, Write};
use std::os::unix::net::UnixStream;
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: gaia timezone  pick the phone's time zone on Ra
       gaia name    ask for the assistant's name on Ra
       gaia voice   let the owner hear and pick the assistant's voice on Ra
       gaia replies let the owner choose short or detailed answers on Ra
       gaia setup   all steps, then mark first-run setup done";
const TTS: &str = "/usr/lib/pantheon/thoth/sherpa-onnx-offline-tts";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["timezone"] => timezone().map(|z| {
            restart_ra();
            format!("the time zone is {z}")
        }),
        ["name"] => name().map(|n| format!("the assistant is called {n}")),
        ["voice"] => voice().map(|v| format!("the assistant speaks with speaker {v}")),
        ["replies"] => replies().map(|r| format!("answers are {r}")),
        ["setup"] => setup(),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(m) => {
            println!("gaia: {m}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("gaia: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The owner's settings file, its text, and Thoth's settings with it applied.
struct Settings {
    path: String,
    owner: String,
    current: thoth::Config,
}

impl Settings {
    fn read() -> Result<Settings, String> {
        let home = std::env::var("HOME").map_err(|_| "HOME is not set")?;
        let path = thoth::owner_conf(&home);
        let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
        let owner = read(&path);
        let current =
            thoth::Config::parse(&format!("{}\n{owner}", read("/etc/pantheon/thoth.conf")));
        Ok(Settings {
            path,
            owner,
            current,
        })
    }

    /// Saves `key` and restarts Thoth so it applies now.
    fn save(&self, key: &str, value: &str) -> Result<(), String> {
        if let Some(dir) = std::path::Path::new(&self.path).parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(&self.path, gaia::set(&self.owner, key, value))
            .map_err(|e| format!("{}: {e}", self.path))?;
        let restarted = Command::new("systemctl")
            .args(["--user", "restart", "pantheon-thoth"])
            .status()
            .is_ok_and(|s| s.success());
        if !restarted {
            eprintln!("gaia: Thoth did not restart; the change applies at its next start");
        }
        Ok(())
    }
}

/// Sends `card` to Ra and returns the connection and the lines Ra sends back.
fn show(card: Vec<String>) -> Result<(UnixStream, Lines<BufReader<UnixStream>>), String> {
    let socket = std::env::var("RA_SOCKET").unwrap_or_else(|_| "/run/ra/ra.sock".into());
    let mut ra = UnixStream::connect(&socket).map_err(|e| format!("{socket}: {e}"))?;
    for line in card {
        writeln!(ra, "{line}").map_err(|e| e.to_string())?;
    }
    let lines = BufReader::new(ra.try_clone().map_err(|e| e.to_string())?).lines();
    Ok((ra, lines))
}

fn ra_error(line: &str) -> Result<(), String> {
    if line.contains("\"error\"") {
        return Err(format!("Ra: {line}"));
    }
    Ok(())
}

fn setup() -> Result<String, String> {
    let z = timezone()?;
    let n = name()?;
    let v = voice()?;
    let r = replies()?;
    let home = std::env::var("HOME").map_err(|_| "HOME is not set")?;
    let done = gaia::setup_done(&home);
    std::fs::write(&done, "").map_err(|e| format!("{done}: {e}"))?;
    // last, as it closes every surface on Ra; setup is marked done so it does not start again
    restart_ra();
    Ok(format!(
        "setup is done: {z}, {n} speaks with speaker {v}, {r} answers"
    ))
}

const ZONES: &str = "/usr/share/zoneinfo/zone1970.tab";

/// The time zone the owner picks, set for the whole phone. Ra keeps the zone it started with, so
/// it needs [`restart_ra`] afterwards.
fn timezone() -> Result<String, String> {
    let table = std::fs::read_to_string(ZONES).map_err(|e| format!("{ZONES}: {e}"))?;
    let mut all: Vec<String> = table
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split('\t').nth(2).map(String::from))
        .collect();
    all.sort();
    let current = std::fs::read_link("/etc/localtime")
        .ok()
        .and_then(|p| gaia::zone_of(p.to_str()?))
        .unwrap_or_else(|| "unknown".into());
    let (mut ra, lines) = show(gaia::zone_card(&current))?;
    for line in lines {
        let line = line.map_err(|e| e.to_string())?;
        match gaia::zone_tap(&line, &all) {
            Some(gaia::ZoneTap::Find(city)) => {
                for l in gaia::zone_matches(&city, &gaia::find_zones(&all, &city)) {
                    writeln!(ra, "{l}").map_err(|e| e.to_string())?;
                }
            }
            Some(gaia::ZoneTap::Pick(z)) => {
                let set = Command::new("sudo")
                    .args(["-n", "timedatectl", "set-timezone", &z])
                    .status()
                    .is_ok_and(|s| s.success());
                return if set {
                    Ok(z)
                } else {
                    Err(format!("could not set the time zone to {z}"))
                };
            }
            None => ra_error(&line)?,
        }
    }
    Err("Ra closed the connection".into())
}

/// Restarts Ra so its clock reads the new time zone.
fn restart_ra() {
    let restarted = Command::new("sudo")
        .args(["-n", "systemctl", "restart", "pantheon-ra"])
        .status()
        .is_ok_and(|s| s.success());
    if !restarted {
        eprintln!("gaia: Ra did not restart; its clock shows the new time zone at its next start");
    }
}

fn name() -> Result<String, String> {
    let s = Settings::read()?;
    // the keyword model spells the wake phrase; without it any name of the right length goes
    let pieces = std::fs::read(format!("{}/wake/bpe.model", s.current.models))
        .ok()
        .and_then(|m| thoth::bpe_pieces(&m));
    let (mut ra, lines) = show(gaia::card(&s.current.name))?;
    for line in lines {
        let line = line.map_err(|e| e.to_string())?;
        let Some(typed) = gaia::saved(&line) else {
            ra_error(&line)?;
            continue;
        };
        match gaia::check(&typed, pieces.as_deref()) {
            Err(why) => writeln!(ra, "{}", gaia::error(&why)).map_err(|e| e.to_string())?,
            Ok(n) => {
                s.save("NAME", &n)?;
                return Ok(n);
            }
        }
    }
    Err("Ra closed the connection".into())
}

fn voice() -> Result<i32, String> {
    let s = Settings::read()?;
    let (mut ra, lines) = show(gaia::voice_card(s.current.speaker))?;
    for line in lines {
        let line = line.map_err(|e| e.to_string())?;
        match gaia::picked(&line) {
            Some(gaia::Pick::Try(v)) => {
                writeln!(ra, "{}", gaia::chosen(v)).map_err(|e| e.to_string())?;
                say(&s.current, v);
            }
            Some(gaia::Pick::Save(v)) => {
                s.save("SPEAKER", &v.to_string())?;
                return Ok(v);
            }
            None => ra_error(&line)?,
        }
    }
    Err("Ra closed the connection".into())
}

fn replies() -> Result<String, String> {
    let s = Settings::read()?;
    let (_ra, lines) = show(gaia::replies_card())?;
    for line in lines {
        let line = line.map_err(|e| e.to_string())?;
        match gaia::replies(&line) {
            Some(r) => {
                s.save("REPLIES", &r)?;
                return Ok(r);
            }
            None => ra_error(&line)?,
        }
    }
    Err("Ra closed the connection".into())
}

/// Plays a short greeting in voice `speaker`. A failure is logged: the owner can still pick.
fn say(cfg: &thoth::Config, speaker: i32) {
    let dir = format!("{}/tts", cfg.models);
    let wav = std::env::temp_dir().join("gaia-voice.wav");
    let made = Command::new(TTS)
        .arg(format!("--vits-model={dir}/model.onnx"))
        .arg(format!("--vits-tokens={dir}/tokens.txt"))
        .arg(format!("--vits-data-dir={dir}/espeak-ng-data"))
        .arg(format!("--sid={speaker}"))
        .arg(format!("--output-filename={}", wav.display()))
        .arg(format!("Hello, I am {}. How can I help?", cfg.name))
        .output()
        .is_ok_and(|o| o.status.success());
    let played = made
        && Command::new("paplay")
            .arg(format!("--device={}", cfg.sink))
            .arg(&wav)
            .status()
            .is_ok_and(|s| s.success());
    if !played {
        eprintln!("gaia: could not play voice {speaker}");
    }
    let _ = std::fs::remove_file(&wav);
}
