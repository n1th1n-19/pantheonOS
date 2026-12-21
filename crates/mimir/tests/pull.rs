use mimir::{Catalog, Model, PullError, pull};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

fn tmp() -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "mimir-pull-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn sha(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A model whose file holds its own name, as the fake downloader writes it.
fn model(file_sha: &str, mmproj: bool) -> Model {
    let mut t = format!(
        r#"
[[model]]
id = "tiny"
name = "Tiny"
job = "chat"
repo = "org/tiny-GGUF"
revision = "0123456789abcdef0123456789abcdef01234567"
file = "tiny-Q4_0.gguf"
bytes = 14
sha256 = "{file_sha}"
license = "apache-2.0"
kv_f16_bytes_per_token = 1024
default_ctx = 2048
"#
    );
    if mmproj {
        t += &format!(
            "[model.mmproj]\nfile = \"mmproj-tiny.gguf\"\nbytes = 16\nsha256 = \"{}\"\n",
            sha("mmproj-tiny.gguf")
        );
    }
    Catalog::parse(&t).unwrap().models.remove(0)
}

/// A downloader called as `fake OUT URL`: appends the URL's last part to OUT, then runs `then`.
fn fake(dir: &Path, then: &str) -> Vec<String> {
    let p = dir.join("fake-curl");
    std::fs::write(
        &p,
        format!("#!/bin/sh\nprintf '%s' \"${{2##*/}}\" >>\"$1\"\n{then}\n"),
    )
    .unwrap();
    // run through sh: exec'ing a file just written fails with ETXTBSY while parallel tests fork
    vec!["sh".to_string(), p.to_string_lossy().into_owned()]
}

#[test]
fn pulls_into_a_folder_named_by_the_model_id() {
    let d = tmp();
    let m = model(&sha("tiny-Q4_0.gguf"), false);
    let got = pull(&m, &d, &fake(&d, "exit 0")).unwrap();
    assert_eq!(got, d.join("tiny"));
    assert_eq!(
        std::fs::read_to_string(d.join("tiny/tiny-Q4_0.gguf")).unwrap(),
        "tiny-Q4_0.gguf"
    );
    assert!(!d.join("tiny/tiny-Q4_0.gguf.part").exists());
}

#[test]
fn a_wrong_hash_leaves_no_file_behind() {
    let d = tmp();
    let m = model(&sha("something else"), false);
    let err = pull(&m, &d, &fake(&d, "exit 0")).unwrap_err();
    assert!(matches!(err, PullError::HashMismatch(f) if f == "tiny-Q4_0.gguf"));
    assert!(!d.join("tiny/tiny-Q4_0.gguf").exists());
    assert!(!d.join("tiny/tiny-Q4_0.gguf.part").exists());
}

#[test]
fn a_failed_download_keeps_the_part_to_resume() {
    let d = tmp();
    let m = model(&sha("tiny-Q4_0.gguf"), false);
    let err = pull(&m, &d, &fake(&d, "exit 18")).unwrap_err();
    assert!(matches!(err, PullError::Download(_)));
    assert!(d.join("tiny/tiny-Q4_0.gguf.part").exists());
    assert!(!d.join("tiny/tiny-Q4_0.gguf").exists());
}

#[test]
fn a_verified_file_is_not_downloaded_again() {
    let d = tmp();
    let m = model(&sha("tiny-Q4_0.gguf"), false);
    pull(&m, &d, &fake(&d, "exit 0")).unwrap();
    pull(&m, &d, &["false".to_string()]).unwrap();
}

#[test]
fn the_vision_projector_goes_next_to_the_model() {
    let d = tmp();
    let m = model(&sha("tiny-Q4_0.gguf"), true);
    pull(&m, &d, &fake(&d, "exit 0")).unwrap();
    assert_eq!(
        std::fs::read_to_string(d.join("tiny/mmproj-tiny.gguf")).unwrap(),
        "mmproj-tiny.gguf"
    );
}
