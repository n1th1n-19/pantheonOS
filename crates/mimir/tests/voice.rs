use mimir::{Catalog, PullError, VoiceJob, pull_voice};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

fn tmp() -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "mimir-voice-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn sha_file(p: &Path) -> String {
    Sha256::digest(std::fs::read(p).unwrap())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A downloader called as `fake OUT URL` that copies `src` to OUT and counts its calls.
fn fake(dir: &Path, src: &Path) -> Vec<String> {
    let p = dir.join("fake-curl");
    std::fs::write(
        &p,
        format!(
            "#!/bin/sh\ncp '{}' \"$1\"\necho x >>'{}'\n",
            src.display(),
            dir.join("calls").display()
        ),
    )
    .unwrap();
    // run through sh: exec'ing a file just written fails with ETXTBSY while parallel tests fork
    vec!["sh".into(), p.display().to_string()]
}

fn calls(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls"))
        .map(|s| s.lines().count())
        .unwrap_or(0)
}

fn voice_toml(id: &str, job: &str, url: &str, bytes: u64, sha256: &str, place: &str) -> String {
    format!(
        r#"
[[voice]]
id = "{id}"
name = "Test voice model"
job = "{job}"
url = "{url}"
bytes = {bytes}
sha256 = "{sha256}"
license = "apache-2.0"
place = {{ {place} }}
"#
    )
}

#[test]
fn the_builtin_catalog_has_one_voice_model_for_each_job_thoth_needs() {
    let c = Catalog::builtin();
    for job in [VoiceJob::Wake, VoiceJob::Stt, VoiceJob::Tts, VoiceJob::Vad] {
        let v = c.voices.iter().find(|v| v.job == job);
        let v = v.unwrap_or_else(|| panic!("no {job:?} model"));
        assert!(v.url.starts_with("https://"));
        assert!(!v.place.is_empty());
    }
}

#[test]
fn rejects_voice_models_that_are_not_pinned_or_place_files_outside_their_folder() {
    let sha = "a".repeat(64);
    let ok = voice_toml(
        "v",
        "vad",
        "https://x/v.onnx",
        1,
        &sha,
        r#""m.onnx" = "v.onnx""#,
    );
    assert!(Catalog::parse(&ok).is_ok());
    for bad in [
        voice_toml(
            "v",
            "vad",
            "https://x/v.onnx",
            1,
            "abc",
            r#""m.onnx" = "v.onnx""#,
        ),
        voice_toml(
            "v",
            "vad",
            "http://x/v.onnx",
            1,
            &sha,
            r#""m.onnx" = "v.onnx""#,
        ),
        voice_toml("v", "vad", "https://x/v.onnx", 1, &sha, ""),
        voice_toml(
            "v",
            "vad",
            "https://x/v.onnx",
            1,
            &sha,
            r#""../m.onnx" = "v.onnx""#,
        ),
        voice_toml(
            "v",
            "vad",
            "https://x/v.onnx",
            1,
            &sha,
            r#""m.onnx" = "../v.onnx""#,
        ),
    ] {
        assert!(Catalog::parse(&bad).is_err(), "accepted:\n{bad}");
    }
}

#[test]
fn a_voice_id_cannot_repeat_a_language_model_id() {
    let sha = "a".repeat(64);
    let text = format!(
        "{}\n{}",
        r#"
[[model]]
id = "same"
name = "Same"
job = "chat"
repo = "org/x"
revision = "0123456789abcdef0123456789abcdef01234567"
file = "x.gguf"
bytes = 1
sha256 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
license = "mit"
kv_f16_bytes_per_token = 1
default_ctx = 1
"#,
        voice_toml(
            "same",
            "vad",
            "https://x/v.onnx",
            1,
            &sha,
            r#""m.onnx" = "v.onnx""#
        )
    );
    assert!(Catalog::parse(&text).is_err());
}

#[test]
fn a_single_file_is_verified_and_placed_under_its_job() {
    let d = tmp();
    let src = d.join("silero_vad_v5.onnx");
    std::fs::write(&src, "vad weights").unwrap();
    let t = voice_toml(
        "vad",
        "vad",
        "https://x/silero_vad_v5.onnx",
        11,
        &sha_file(&src),
        r#""silero_vad.onnx" = "silero_vad_v5.onnx""#,
    );
    let v = Catalog::parse(&t).unwrap().voices.remove(0);
    let out = d.join("voice");
    let dest = pull_voice(&v, &out, &fake(&d, &src)).unwrap();
    assert_eq!(dest, out.join("vad"));
    assert_eq!(
        std::fs::read_to_string(out.join("vad/silero_vad.onnx")).unwrap(),
        "vad weights"
    );
    // already there: nothing downloaded again
    pull_voice(&v, &out, &fake(&d, &src)).unwrap();
    assert_eq!(calls(&d), 1);
}

#[test]
fn an_archive_is_unpacked_and_its_files_and_folders_placed() {
    let d = tmp();
    let m = d.join("pkg/model-x");
    std::fs::create_dir_all(m.join("espeak-ng-data/voices")).unwrap();
    std::fs::write(m.join("model-x.onnx"), "weights").unwrap();
    std::fs::write(m.join("espeak-ng-data/voices/en"), "en").unwrap();
    std::fs::write(m.join("README.md"), "not placed").unwrap();
    let archive = d.join("model-x.tar.bz2");
    let ok = Command::new("tar")
        .args(["cjf"])
        .arg(&archive)
        .args(["-C"])
        .arg(d.join("pkg"))
        .arg("model-x")
        .status()
        .unwrap();
    assert!(ok.success());
    let t = voice_toml(
        "tts",
        "tts",
        "https://x/model-x.tar.bz2",
        std::fs::metadata(&archive).unwrap().len(),
        &sha_file(&archive),
        r#""model.onnx" = "model-x/model-x.onnx", "espeak-ng-data" = "model-x/espeak-ng-data""#,
    );
    let v = Catalog::parse(&t).unwrap().voices.remove(0);
    let out = d.join("voice");
    pull_voice(&v, &out, &fake(&d, &archive)).unwrap();
    assert_eq!(
        std::fs::read_to_string(out.join("tts/model.onnx")).unwrap(),
        "weights"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("tts/espeak-ng-data/voices/en")).unwrap(),
        "en"
    );
    assert!(!out.join("tts/README.md").exists());
    assert!(!out.join("tts/model-x.tar.bz2").exists());
}

#[test]
fn a_download_with_the_wrong_hash_places_nothing() {
    let d = tmp();
    let src = d.join("v.onnx");
    std::fs::write(&src, "tampered").unwrap();
    let t = voice_toml(
        "vad",
        "vad",
        "https://x/v.onnx",
        8,
        &"0".repeat(64),
        r#""silero_vad.onnx" = "v.onnx""#,
    );
    let v = Catalog::parse(&t).unwrap().voices.remove(0);
    let out = d.join("voice");
    let e = pull_voice(&v, &out, &fake(&d, &src)).unwrap_err();
    assert!(matches!(e, PullError::HashMismatch(_)));
    assert!(!out.join("vad/silero_vad.onnx").exists());
}
