//! Horus: the phone's cameras. Frames come from Android's camera service through GStreamer's
//! `droidcamsrc`, which runs as a separate process (the armhf bridge), so Horus itself never loads
//! vendor libraries.

use serde::Deserialize;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Facing {
    Back,
    Front,
}

/// One camera as the phone's camera service numbers it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Camera {
    pub id: u32,
    pub facing: Facing,
    /// Degrees to turn a frame clockwise so it is upright with the phone held in portrait
    /// (Android's camera orientation).
    pub rotation: u32,
}

/// `/etc/pantheon/horus.toml`, installed by the phone's device overlay.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Config {
    #[serde(rename = "camera")]
    pub cameras: Vec<Camera>,
    /// Time for auto exposure and focus to settle, from the first frame, before a frame is kept.
    #[serde(default = "default_warmup_ms")]
    pub warmup_ms: u64,
    /// The command that runs a GStreamer pipeline with the camera stack's library path.
    #[serde(default = "default_launcher")]
    pub launcher: Vec<String>,
}

fn default_warmup_ms() -> u64 {
    1000
}

/// How long the camera may take to give its first frame (about 2.6 s on the F13).
const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(10);

fn default_launcher() -> Vec<String> {
    vec!["pantheon-camera-env".into(), "gst-launch-1.0".into()]
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        for c in &config.cameras {
            if flip_method(c.rotation).is_none() {
                return Err(format!(
                    "camera {}: rotation {} is not 0, 90, 180 or 270",
                    c.id, c.rotation
                ));
            }
        }
        Ok(config)
    }

    pub fn camera(&self, id: u32) -> Option<&Camera> {
        self.cameras.iter().find(|c| c.id == id)
    }
}

/// GStreamer's `videoflip` method for a clockwise rotation in degrees.
pub fn flip_method(rotation: u32) -> Option<&'static str> {
    match rotation {
        0 => Some("none"),
        90 => Some("clockwise"),
        180 => Some("rotate-180"),
        270 => Some("counterclockwise"),
        _ => None,
    }
}

/// The pipeline arguments after the launcher: frames from `cam`, upright, as JPEGs in `dir`, keeping
/// only the newest.
// shortcut: photos come from the preview stream (2400x1080 on the F13); full-resolution stills
// need droidcamsrc's image pad and its start-capture signal, which gst-launch cannot send.
pub fn pipeline(cam: &Camera, dir: &Path) -> Vec<String> {
    let flip = flip_method(cam.rotation).unwrap_or("none");
    [
        "-e".to_string(),
        "droidcamsrc".into(),
        format!("camera-device={}", cam.id),
        "!".into(),
        "video/x-raw,format=NV21".into(),
        "!".into(),
        "videoconvert".into(),
        "!".into(),
        "videoflip".into(),
        format!("method={flip}"),
        "!".into(),
        "jpegenc".into(),
        "!".into(),
        "multifilesink".into(),
        format!("location={}/frame%05d.jpg", dir.display()),
        "max-files=1".into(),
    ]
    .into()
}

/// Takes an upright photo with `cam` and writes it to `out` as a JPEG.
pub fn take_photo(config: &Config, cam: &Camera, out: &Path) -> Result<(), String> {
    let (launcher, launcher_args) = config
        .launcher
        .split_first()
        .ok_or("the launcher is empty")?;
    static SHOT: AtomicU32 = AtomicU32::new(0);
    let shot = SHOT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("horus-{}-{shot}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let result = run_pipeline(config, launcher, launcher_args, cam, &dir)
        .and_then(|()| newest_frame(&dir))
        .and_then(|frame| {
            std::fs::copy(&frame, out)
                .map(drop)
                .map_err(|e| format!("{}: {e}", out.display()))
        });
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn run_pipeline(
    config: &Config,
    launcher: &str,
    launcher_args: &[String],
    cam: &Camera,
    dir: &Path,
) -> Result<(), String> {
    let mut child = Command::new(launcher)
        .args(launcher_args)
        .args(pipeline(cam, dir))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{launcher}: {e}"))?;
    let start = Instant::now();
    while newest_frame(dir).is_err() && start.elapsed() < FIRST_FRAME_TIMEOUT {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            return Ok(());
        }
        sleep(Duration::from_millis(50));
    }
    sleep(Duration::from_millis(config.warmup_ms));
    if child.try_wait().map_err(|e| e.to_string())?.is_none() {
        // SIGINT makes gst-launch -e send end-of-stream, so the last JPEG is complete
        let _ = Command::new("kill")
            .args(["-INT", &child.id().to_string()])
            .status();
        let deadline = Instant::now() + Duration::from_secs(5);
        while child.try_wait().map_err(|e| e.to_string())?.is_none() {
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            sleep(Duration::from_millis(50));
        }
    }
    Ok(())
}

fn newest_frame(dir: &Path) -> Result<std::path::PathBuf, String> {
    std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("frame"))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
        .ok_or_else(|| "the camera gave no frame".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const F13: &str = r#"
[[camera]]
id = 0
facing = "back"
rotation = 90

[[camera]]
id = 1
facing = "front"
rotation = 270
"#;

    fn back() -> Camera {
        Camera {
            id: 0,
            facing: Facing::Back,
            rotation: 90,
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("horus-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn parses_the_cameras_and_fills_defaults() {
        let c = Config::parse(F13).unwrap();
        assert_eq!(c.cameras.len(), 2);
        assert_eq!(
            c.camera(1),
            Some(&Camera {
                id: 1,
                facing: Facing::Front,
                rotation: 270
            })
        );
        assert_eq!(c.camera(7), None);
        assert_eq!(c.warmup_ms, 1000);
        assert_eq!(c.launcher, ["pantheon-camera-env", "gst-launch-1.0"]);
    }

    #[test]
    fn rejects_a_rotation_that_is_not_a_quarter_turn() {
        let err = Config::parse(&F13.replace("rotation = 270", "rotation = 45")).unwrap_err();
        assert!(err.contains("camera 1"), "{err}");
        assert!(err.contains("45"), "{err}");
    }

    #[test]
    fn maps_rotations_to_videoflip_methods() {
        assert_eq!(flip_method(0), Some("none"));
        assert_eq!(flip_method(90), Some("clockwise"));
        assert_eq!(flip_method(180), Some("rotate-180"));
        assert_eq!(flip_method(270), Some("counterclockwise"));
        assert_eq!(flip_method(45), None);
    }

    #[test]
    fn pipeline_turns_frames_upright_and_keeps_the_newest_jpeg() {
        let p = pipeline(&back(), Path::new("/tmp/h"));
        assert_eq!(
            p.join(" "),
            "-e droidcamsrc camera-device=0 ! video/x-raw,format=NV21 ! videoconvert \
             ! videoflip method=clockwise ! jpegenc ! multifilesink \
             location=/tmp/h/frame%05d.jpg max-files=1"
        );
    }

    // fake launcher: after DELAY seconds, writes numbered frames until SIGINT, like gst-launch -e;
    // like multifilesink max-files=1 it writes the new frame before removing the old one
    fn fake_camera(d: &Path, delay: &str) -> String {
        let fake = d.join("fake-gst");
        std::fs::write(
            &fake,
            format!(
                "#!/bin/sh\nfor a; do case \"$a\" in location=*) loc=\"${{a#location=}}\";; esac; done\n\
                 dir=\"${{loc%/*}}\"; trap 'exit 0' INT; sleep {delay}; n=0\n\
                 while :; do n=$((n+1)); echo \"frame $n\" >\"$dir/frame$n.jpg\"; rm -f \"$dir/frame$((n-1)).jpg\"; sleep 0.05; done\n"
            ),
        )
        .unwrap();
        Command::new("chmod").arg("+x").arg(&fake).status().unwrap();
        fake.display().to_string()
    }

    fn kept_frame(out: &Path) -> u32 {
        let text = std::fs::read_to_string(out).unwrap();
        text.trim().trim_start_matches("frame ").parse().unwrap()
    }

    #[test]
    fn takes_a_photo_with_the_newest_frame_after_warmup() {
        let d = scratch("photo");
        let config = Config {
            cameras: vec![back()],
            warmup_ms: 400,
            launcher: vec![fake_camera(&d, "0")],
        };
        let out = d.join("photo.jpg");
        take_photo(&config, &back(), &out).unwrap();
        let n = kept_frame(&out);
        assert!(n > 3, "kept frame {n}, expected one taken after the warmup");
    }

    #[test]
    fn the_warmup_starts_at_the_first_frame_not_at_launch() {
        // the F13's camera gives its first frame about 2.6 s after launch
        let d = scratch("slow");
        let config = Config {
            cameras: vec![back()],
            warmup_ms: 300,
            launcher: vec![fake_camera(&d, "0.8")],
        };
        let out = d.join("photo.jpg");
        take_photo(&config, &back(), &out).unwrap();
        let n = kept_frame(&out);
        assert!(n > 2, "kept frame {n}, expected one taken after the warmup");
    }

    #[test]
    fn says_so_when_the_camera_gives_no_frame() {
        let d = scratch("noframe");
        let config = Config {
            cameras: vec![back()],
            warmup_ms: 100,
            launcher: vec!["true".into()],
        };
        let err = take_photo(&config, &back(), &d.join("photo.jpg")).unwrap_err();
        assert!(err.contains("no frame"), "{err}");
    }
}

#[cfg(test)]
mod device_configs {
    use super::*;

    #[test]
    fn the_f13_config_parses() {
        let text = include_str!("../../../devices/f13/rootfs/overlay/etc/pantheon/horus.toml");
        let c = Config::parse(text).unwrap();
        assert_eq!(c.camera(0).map(|c| c.facing), Some(Facing::Back));
        assert_eq!(c.camera(1).map(|c| c.rotation), Some(270));
    }
}
