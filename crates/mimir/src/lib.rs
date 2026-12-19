//! Mimir, the PantheonOS model manager: reads the model catalog, decides whether a model fits in
//! memory before loading it, and verifies downloaded files.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt;
use std::io::Read;
use std::path::Path;

/// Memory llama.cpp needs besides weights and KV cache (compute and output-logits buffers, the
/// server itself) when a model has no measured `runtime_bytes`. Measured values on the F13 ranged
/// from 443 to 793 MiB; the output buffer grows with vocabulary size, so the default is the high end.
pub const DEFAULT_RUNTIME_BYTES: u64 = 800 << 20;

const BUILTIN: &str = include_str!("../catalog.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Job {
    Chat,
    Vision,
    Embedding,
    Tools,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileRef {
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub job: Job,
    pub repo: String,
    pub revision: String,
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
    pub license: String,
    pub kv_f16_bytes_per_token: u64,
    pub default_ctx: u32,
    /// Measured runtime overhead for this model (see DEFAULT_RUNTIME_BYTES).
    pub runtime_bytes: Option<u64>,
    pub mmproj: Option<FileRef>,
}

impl Model {
    /// Download address on Hugging Face, pinned to the catalog's commit.
    pub fn url(&self) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo, self.revision, self.file
        )
    }
}

#[derive(Debug, Deserialize)]
struct RawCatalog {
    #[serde(default)]
    model: Vec<Model>,
}

#[derive(Debug)]
pub struct Catalog {
    pub models: Vec<Model>,
}

#[derive(Debug)]
pub enum CatalogError {
    Toml(String),
    DuplicateId(String),
    Invalid {
        id: String,
        field: &'static str,
        reason: String,
    },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CatalogError::Toml(e) => write!(f, "catalog is not valid TOML: {e}"),
            CatalogError::DuplicateId(id) => write!(f, "model id {id} appears more than once"),
            CatalogError::Invalid { id, field, reason } => {
                write!(f, "model {id}: {field} {reason}")
            }
        }
    }
}

impl std::error::Error for CatalogError {}

fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Catalog {
    pub fn parse(text: &str) -> Result<Catalog, CatalogError> {
        let raw: RawCatalog =
            toml::from_str(text).map_err(|e| CatalogError::Toml(e.to_string()))?;
        let mut seen = HashSet::new();
        for m in &raw.model {
            if !seen.insert(m.id.clone()) {
                return Err(CatalogError::DuplicateId(m.id.clone()));
            }
            let invalid = |field: &'static str, reason: &str| CatalogError::Invalid {
                id: m.id.clone(),
                field,
                reason: reason.to_string(),
            };
            if !is_hex(&m.sha256, 64) {
                return Err(invalid("sha256", "must be 64 hex characters"));
            }
            if !is_hex(&m.revision, 40) {
                return Err(invalid(
                    "revision",
                    "must be a 40-character commit, not a branch",
                ));
            }
            if m.bytes == 0 {
                return Err(invalid("bytes", "must be greater than 0"));
            }
            if m.license.trim().is_empty() {
                return Err(invalid("license", "must be set"));
            }
            if let Some(p) = &m.mmproj
                && !is_hex(&p.sha256, 64)
            {
                return Err(invalid("sha256", "of mmproj must be 64 hex characters"));
            }
        }
        Ok(Catalog { models: raw.model })
    }

    /// The catalog shipped with PantheonOS.
    pub fn builtin() -> Catalog {
        Catalog::parse(BUILTIN).expect("the shipped catalog is checked by tests")
    }

    pub fn get(&self, id: &str) -> Option<&Model> {
        self.models.iter().find(|m| m.id == id)
    }
}

/// KV cache element type, as passed to llama.cpp with -ctk/-ctv.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cache {
    F16,
    /// 34 bytes per block of 32 values (32 one-byte values and an f16 scale).
    Q8_0,
}

pub fn kv_bytes(model: &Model, ctx: u32, cache: Cache) -> u64 {
    let f16 = model.kv_f16_bytes_per_token * u64::from(ctx);
    match cache {
        Cache::F16 => f16,
        Cache::Q8_0 => f16 * 34 / 64,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fit {
    pub need: u64,
    pub available: u64,
    pub fits: bool,
}

/// Whether a model can be loaded with `available` bytes of memory (MemAvailable).
pub fn check_fit(model: &Model, ctx: u32, cache: Cache, available: u64) -> Fit {
    let mmproj = model.mmproj.as_ref().map_or(0, |p| p.bytes);
    let runtime = model.runtime_bytes.unwrap_or(DEFAULT_RUNTIME_BYTES);
    let need = model.bytes + mmproj + kv_bytes(model, ctx, cache) + runtime;
    Fit {
        need,
        available,
        fits: need <= available,
    }
}

/// MemAvailable from the text of /proc/meminfo, in bytes.
pub fn mem_available(meminfo: &str) -> Option<u64> {
    meminfo.lines().find_map(|line| {
        let rest = line.strip_prefix("MemAvailable:")?;
        let kb: u64 = rest.trim().trim_end_matches("kB").trim().parse().ok()?;
        Some(kb * 1024)
    })
}

/// Whether the file at `path` has the given SHA-256 (lowercase or uppercase hex).
pub fn verify_file(path: &Path, sha256: &str) -> std::io::Result<bool> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let got: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(got.eq_ignore_ascii_case(sha256))
}
