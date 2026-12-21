//! Mimir, the PantheonOS model manager: reads the model catalog, decides whether a model fits in
//! memory before loading it, and verifies downloaded files.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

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
        self.file_url(&self.file)
    }

    /// Address of another file of the same repository and commit (the vision projector).
    pub fn file_url(&self, file: &str) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo, self.revision, file
        )
    }
}

/// What a voice model does for Thoth; also the folder it goes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoiceJob {
    Wake,
    Stt,
    Tts,
    Vad,
}

impl VoiceJob {
    pub fn folder(self) -> &'static str {
        match self {
            VoiceJob::Wake => "wake",
            VoiceJob::Stt => "stt",
            VoiceJob::Tts => "tts",
            VoiceJob::Vad => "vad",
        }
    }
}

/// A speech model for Thoth: one file or one `.tar.bz2` archive, pinned by its SHA-256 (sherpa-onnx
/// publishes them as GitHub release files, which have no commit to pin).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    pub id: String,
    pub name: String,
    pub job: VoiceJob,
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
    pub license: String,
    /// Name in the job's folder = path in the archive (or the downloaded file's own name).
    pub place: BTreeMap<String, String>,
}

impl Voice {
    fn download_name(&self) -> &str {
        self.url.rsplit('/').next().unwrap_or(&self.url)
    }
}

#[derive(Debug, Deserialize)]
struct RawCatalog {
    #[serde(default)]
    model: Vec<Model>,
    #[serde(default)]
    voice: Vec<Voice>,
}

#[derive(Debug)]
pub struct Catalog {
    pub models: Vec<Model>,
    pub voices: Vec<Voice>,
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
        for v in &raw.voice {
            if !seen.insert(v.id.clone()) {
                return Err(CatalogError::DuplicateId(v.id.clone()));
            }
            let invalid = |field: &'static str, reason: &str| CatalogError::Invalid {
                id: v.id.clone(),
                field,
                reason: reason.to_string(),
            };
            if !is_hex(&v.sha256, 64) {
                return Err(invalid("sha256", "must be 64 hex characters"));
            }
            if !v.url.starts_with("https://") {
                return Err(invalid("url", "must be https"));
            }
            if v.bytes == 0 {
                return Err(invalid("bytes", "must be greater than 0"));
            }
            if v.license.trim().is_empty() {
                return Err(invalid("license", "must be set"));
            }
            if v.place.is_empty() {
                return Err(invalid("place", "must name at least one file"));
            }
            for (to, from) in &v.place {
                if to.is_empty() || to.contains('/') || to.starts_with('.') {
                    return Err(invalid("place", "names must be plain file names"));
                }
                let from = Path::new(from);
                if from.is_absolute()
                    || from
                        .components()
                        .any(|c| matches!(c, std::path::Component::ParentDir))
                {
                    return Err(invalid("place", "sources must stay inside the download"));
                }
            }
        }
        Ok(Catalog {
            models: raw.model,
            voices: raw.voice,
        })
    }

    /// The catalog shipped with PantheonOS.
    pub fn builtin() -> Catalog {
        Catalog::parse(BUILTIN).expect("the shipped catalog is checked by tests")
    }

    pub fn get(&self, id: &str) -> Option<&Model> {
        self.models.iter().find(|m| m.id == id)
    }

    pub fn voice(&self, id: &str) -> Option<&Voice> {
        self.voices.iter().find(|v| v.id == id)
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

/// How `mimir pull` downloads: this command, then the output file and the URL. curl fails on HTTP
/// errors (-f), resumes a partial file (-C -) and shows a one-line progress bar (-#).
pub const DOWNLOADER: [&str; 8] = ["curl", "-#", "-fL", "--retry", "3", "-C", "-", "-o"];

#[derive(Debug)]
pub enum PullError {
    /// The downloader could not run or failed; the partial file is kept for the next try.
    Download(String),
    /// The downloaded file does not match the catalog; it was deleted.
    HashMismatch(String),
    /// A voice archive could not be unpacked or lacks a file the catalog places.
    Unpack(String),
    Io(std::io::Error),
}

impl fmt::Display for PullError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PullError::Download(e) => write!(f, "download failed: {e}"),
            PullError::HashMismatch(file) => {
                write!(f, "{file} does not match the catalog hash; deleted it")
            }
            PullError::Unpack(e) => write!(f, "{e}"),
            PullError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl From<std::io::Error> for PullError {
    fn from(e: std::io::Error) -> Self {
        PullError::Io(e)
    }
}

/// Downloads a model (and its vision projector) into `dir/<id>/`, where Athena's router finds it
/// under the catalog id. Each file is fetched to `<file>.part`, checked against the catalog hash
/// and only then renamed. Files that are already there and verify are not fetched again.
pub fn pull(model: &Model, dir: &Path, downloader: &[String]) -> Result<PathBuf, PullError> {
    let Some((program, args)) = downloader.split_first() else {
        return Err(PullError::Download("no downloader".into()));
    };
    let dest = dir.join(&model.id);
    std::fs::create_dir_all(&dest)?;
    let files = std::iter::once((&model.file, &model.sha256))
        .chain(model.mmproj.iter().map(|p| (&p.file, &p.sha256)));
    for (file, sha256) in files {
        let path = dest.join(file);
        if path.exists() && verify_file(&path, sha256)? {
            continue;
        }
        let part = dest.join(format!("{file}.part"));
        let status = Command::new(program)
            .args(args)
            .arg(&part)
            .arg(model.file_url(file))
            .status()
            .map_err(|e| PullError::Download(format!("{program}: {e}")))?;
        if !status.success() {
            return Err(PullError::Download(format!(
                "{file}: {program} exited with {status}"
            )));
        }
        if !verify_file(&part, sha256)? {
            std::fs::remove_file(&part)?;
            return Err(PullError::HashMismatch(file.clone()));
        }
        std::fs::rename(&part, &path)?;
    }
    Ok(dest)
}

/// Downloads a voice model into `dir/<job>/` and places the files the catalog names there. The
/// download is checked against the catalog hash before anything is unpacked; a `.mimir-<id>` file
/// records the hash so that a second pull with everything in place downloads nothing.
pub fn pull_voice(voice: &Voice, dir: &Path, downloader: &[String]) -> Result<PathBuf, PullError> {
    let Some((program, args)) = downloader.split_first() else {
        return Err(PullError::Download("no downloader".into()));
    };
    let dest = dir.join(voice.job.folder());
    std::fs::create_dir_all(&dest)?;
    let marker = dest.join(format!(".mimir-{}", voice.id));
    let done = std::fs::read_to_string(&marker).is_ok_and(|s| s.trim() == voice.sha256)
        && voice.place.keys().all(|to| dest.join(to).exists());
    if done {
        return Ok(dest);
    }
    // the partial download stays here for curl to resume
    let work = dest.join(format!(".mimir-{}.work", voice.id));
    std::fs::create_dir_all(&work)?;
    let name = voice.download_name();
    let part = work.join(format!("{name}.part"));
    let status = Command::new(program)
        .args(args)
        .arg(&part)
        .arg(&voice.url)
        .status()
        .map_err(|e| PullError::Download(format!("{program}: {e}")))?;
    if !status.success() {
        return Err(PullError::Download(format!(
            "{name}: {program} exited with {status}"
        )));
    }
    if !verify_file(&part, &voice.sha256)? {
        std::fs::remove_file(&part)?;
        return Err(PullError::HashMismatch(name.to_string()));
    }
    let file = work.join(name);
    std::fs::rename(&part, &file)?;
    let root = if name.ends_with(".tar.bz2") {
        let x = work.join("unpacked");
        std::fs::create_dir_all(&x)?;
        let ok = Command::new("tar")
            .arg("xjf")
            .arg(&file)
            .arg("-C")
            .arg(&x)
            .status()
            .map_err(|e| PullError::Unpack(format!("tar: {e}")))?;
        if !ok.success() {
            return Err(PullError::Unpack(format!("tar could not unpack {name}")));
        }
        x
    } else {
        work.clone()
    };
    for (to, from) in &voice.place {
        let target = dest.join(to);
        if target.is_dir() {
            std::fs::remove_dir_all(&target)?;
        }
        std::fs::rename(root.join(from), &target)
            .map_err(|e| PullError::Unpack(format!("{from} from {name}: {e}")))?;
    }
    std::fs::remove_dir_all(&work)?;
    std::fs::write(&marker, &voice.sha256)?;
    Ok(dest)
}
