use mimir::{Cache, Catalog, CatalogError, check_fit, kv_bytes, mem_available, verify_file};

const ONE: &str = r#"
[[model]]
id = "tiny"
name = "Tiny"
job = "chat"
repo = "org/tiny-GGUF"
revision = "0123456789abcdef0123456789abcdef01234567"
file = "tiny-Q4_0.gguf"
bytes = 1000000
sha256 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
license = "apache-2.0"
kv_f16_bytes_per_token = 1024
default_ctx = 2048
"#;

#[test]
fn parses_a_valid_catalog() {
    let c = Catalog::parse(ONE).unwrap();
    assert_eq!(c.models.len(), 1);
    assert_eq!(c.get("tiny").unwrap().bytes, 1_000_000);
    assert!(c.get("nope").is_none());
}

#[test]
fn rejects_duplicate_ids() {
    let twice = format!("{ONE}\n{ONE}");
    assert!(matches!(Catalog::parse(&twice), Err(CatalogError::DuplicateId(id)) if id == "tiny"));
}

#[test]
fn rejects_a_bad_sha256() {
    let bad = ONE.replace(&"a".repeat(64), "abc");
    assert!(matches!(
        Catalog::parse(&bad),
        Err(CatalogError::Invalid {
            field: "sha256",
            ..
        })
    ));
}

#[test]
fn rejects_an_unpinned_revision() {
    let bad = ONE.replace("0123456789abcdef0123456789abcdef01234567", "main");
    assert!(matches!(
        Catalog::parse(&bad),
        Err(CatalogError::Invalid {
            field: "revision",
            ..
        })
    ));
}

#[test]
fn rejects_an_unknown_job() {
    let bad = ONE.replace("job = \"chat\"", "job = \"dance\"");
    assert!(matches!(Catalog::parse(&bad), Err(CatalogError::Toml(_))));
}

#[test]
fn the_shipped_catalog_is_valid() {
    let c = Catalog::builtin();
    assert!(c.models.len() >= 5);
    assert!(c.get("qwen3.5-2b").is_some());
    assert!(c.get("smolvlm2-500m").unwrap().mmproj.is_some());
}

#[test]
fn kv_cache_size_follows_context_and_cache_type() {
    let c = Catalog::builtin();
    let q = c.get("qwen3.5-2b").unwrap();
    assert_eq!(kv_bytes(q, 4096, Cache::F16), 12288 * 4096);
    // q8_0 stores 34 bytes per 32 values, f16 stores 64.
    assert_eq!(kv_bytes(q, 4096, Cache::Q8_0), 12288 * 4096 * 34 / 64);
}

#[test]
fn fit_counts_weights_projector_cache_and_runtime() {
    let c = Catalog::builtin();
    let v = c.get("smolvlm2-500m").unwrap();
    let f = check_fit(v, 4096, Cache::Q8_0, 4 << 30);
    let mmproj = v.mmproj.as_ref().unwrap().bytes;
    assert_eq!(
        f.need,
        v.bytes + mmproj + kv_bytes(v, 4096, Cache::Q8_0) + mimir::DEFAULT_RUNTIME_BYTES
    );
    assert!(f.fits);
}

#[test]
fn measured_runtime_overhead_replaces_the_default() {
    let c = Catalog::builtin();
    let q = c.get("qwen3.5-2b").unwrap();
    // Measured on the F13: llama-server VmRSS after load, minus weights and the f16 KV cache at 2048.
    assert_eq!(q.runtime_bytes, Some(831_389_440));
    let f = check_fit(q, 2048, Cache::F16, 4 << 30);
    assert_eq!(
        f.need,
        q.bytes + kv_bytes(q, 2048, Cache::F16) + 831_389_440
    );
}

#[test]
fn need_matches_what_the_phone_used() {
    // VmRSS of llama-server with Granite 4.2 3B at context 2048 on the F13: 2,761,633,792 bytes.
    let c = Catalog::builtin();
    let g = c.get("granite-4.2-3b").unwrap();
    assert_eq!(check_fit(g, 2048, Cache::F16, 4 << 30).need, 2_761_633_792);
}

#[test]
fn granite_3b_does_not_fit_in_two_gigabytes() {
    let c = Catalog::builtin();
    let g = c.get("granite-4.2-3b").unwrap();
    let f = check_fit(g, 4096, Cache::Q8_0, 2 << 30);
    assert!(!f.fits);
    assert!(f.need > f.available);
}

#[test]
fn reads_mem_available_from_meminfo() {
    let meminfo =
        "MemTotal:        3791004 kB\nMemFree:          224724 kB\nMemAvailable:    1990000 kB\n";
    assert_eq!(mem_available(meminfo), Some(1_990_000 * 1024));
    assert_eq!(mem_available("MemTotal: 1 kB\n"), None);
}

#[test]
fn verifies_a_file_against_its_sha256() {
    let dir = std::env::temp_dir().join(format!("mimir-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("f.bin");
    std::fs::write(&path, b"hello").unwrap();
    let good = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
    assert!(verify_file(&path, good).unwrap());
    assert!(!verify_file(&path, &"0".repeat(64)).unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
}
