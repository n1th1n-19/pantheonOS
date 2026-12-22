//! Thor: power. For now, the touch boost: Android's power HAL raises the CPU and GPU clocks when the
//! screen is touched, and nothing does that under Halium, so a drag starts at the lowest clocks.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

/// `/etc/pantheon/touch-boost.conf`: which input device counts as the touchscreen, how long the
/// boost outlasts the last touch event, and what to write to which sysfs file while it lasts.
#[derive(Debug)]
pub struct Config {
    /// Input device name, as in `/sys/class/input/event*/device/name`.
    pub device: String,
    pub hold: Duration,
    /// `(sysfs path, value written while boosted)`.
    pub knobs: Vec<(String, String)>,
    /// What each knob held before the boost, put back by `lower`.
    saved: Vec<String>,
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        let (mut device, mut hold, mut knobs) = (None, Duration::from_millis(500), Vec::new());
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("line {}: {what}: {line}", n + 1);
            match line.split_once('=') {
                Some(("DEVICE", v)) => device = Some(v.trim().to_string()),
                Some(("HOLD_MS", v)) => {
                    hold = Duration::from_millis(v.trim().parse().map_err(|_| bad("not a number"))?)
                }
                Some(("BOOST", v)) => {
                    let (path, value) = v
                        .trim()
                        .split_once(' ')
                        .ok_or_else(|| bad("BOOST needs a path and a value"))?;
                    knobs.push((path.to_string(), value.trim().to_string()));
                }
                _ => return Err(bad("unknown setting")),
            }
        }
        let device = device.ok_or("no DEVICE")?;
        if knobs.is_empty() {
            return Err("no BOOST lines".into());
        }
        Ok(Self {
            device,
            hold,
            knobs,
            saved: Vec::new(),
        })
    }

    /// Saves each knob's value, then writes the boost.
    pub fn raise(&mut self) -> Result<(), String> {
        for (path, value) in &self.knobs {
            let old = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            self.saved.push(old.trim().to_string());
            fs::write(path, value).map_err(|e| format!("{path}: {e}"))?;
        }
        Ok(())
    }

    /// Puts back what `raise` found. Does nothing if nothing was raised.
    pub fn lower(&mut self) -> Result<(), String> {
        let mut err = Ok(());
        for ((path, _), old) in self.knobs.iter().zip(self.saved.drain(..)) {
            // keep going: one stuck knob must not leave the others boosted
            if let Err(e) = fs::write(path, old) {
                err = Err(format!("{path}: {e}"));
            }
        }
        err
    }
}

/// When the boost starts and ends.
#[derive(Debug)]
pub struct Boost {
    hold: Duration,
    until: Option<Instant>,
}

impl Boost {
    pub fn new(hold: Duration) -> Self {
        Self { hold, until: None }
    }

    /// A touch event at `now`. True when the clocks must go up.
    pub fn touch(&mut self, now: Instant) -> bool {
        let raise = self.until.is_none();
        self.until = Some(now + self.hold);
        raise
    }

    /// True when the hold has run out and the clocks must come down.
    pub fn expire(&mut self, now: Instant) -> bool {
        match self.until {
            Some(t) if now >= t => {
                self.until = None;
                true
            }
            _ => false,
        }
    }

    /// How long to wait for the next touch before `expire`; None while not boosted.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.until.map(|t| t.saturating_duration_since(now))
    }
}

/// The `/dev/input` node of the input device called `name`, looked up under `root`
/// (`/sys/class/input`).
pub fn find_device(root: &Path, name: &str) -> Option<String> {
    let mut found: Vec<String> = fs::read_dir(root)
        .ok()?
        .flatten()
        .filter(|e| {
            fs::read_to_string(e.path().join("device/name")).is_ok_and(|n| n.trim() == name)
        })
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|f| f.starts_with("event"))
        .collect();
    found.sort();
    found.first().map(|f| format!("/dev/input/{f}"))
}
