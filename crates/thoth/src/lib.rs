//! Thoth's logic that needs no models: when a spoken question ends, what to ask Hermes, what to
//! read aloud, and the settings. The daemon (`src/main.rs`, feature `engine`) wires it to
//! sherpa-onnx, the microphone and the speaker.

use serde_json::{Value, json};

/// Settings from `/etc/pantheon/thoth.conf` (`KEY=VALUE` lines). Defaults name no device; each
/// phone's overlay sets its own PulseAudio source and sink.
#[derive(Debug, Clone)]
pub struct Config {
    pub source: String,
    pub sink: String,
    pub hermes: String,
    pub model: String,
    pub models: String,
    /// Keyword spotter phrase in the wake model's BPE pieces, with boost and threshold. Unset, it
    /// is "Hey <name>" (see [`wake`]).
    pub wake: Option<String>,
    /// Speaker number in the voice model.
    pub speaker: i32,
    /// The assistant's name, which the owner chooses (the wake phrase says it too).
    pub name: String,
    /// Longer spoken answers (`REPLIES=detailed`); short ones otherwise.
    pub detailed: bool,
}

impl Config {
    pub fn parse(text: &str) -> Config {
        let mut c = Config {
            source: "@DEFAULT_SOURCE@".into(),
            sink: "@DEFAULT_SINK@".into(),
            hermes: "http://127.0.0.1:8081".into(),
            model: "qwen3.5-0.8b".into(),
            models: "/userdata/pantheon/voice".into(),
            wake: None,
            // the clearest of LibriTTS-R speakers 0, 10, 50 and 100 in a speech to text round trip
            speaker: 100,
            name: "Pantheon".into(),
            detailed: false,
        };
        for line in text.lines().map(str::trim) {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim().to_string();
            match k.trim() {
                "SOURCE" => c.source = v,
                "SINK" => c.sink = v,
                "HERMES" => c.hermes = v,
                "MODEL" => c.model = v,
                "MODELS" => c.models = v,
                "WAKE" => c.wake = Some(v),
                "NAME" => c.name = v,
                "REPLIES" => c.detailed = v == "detailed",
                "SPEAKER" => c.speaker = v.parse().unwrap_or(c.speaker),
                _ => {}
            }
        }
        c
    }
}

/// The owner's settings (Gaia writes `NAME` here), read after `/etc/pantheon/thoth.conf` so
/// they win.
pub fn owner_conf(home: &str) -> String {
    format!("{home}/.config/pantheon/thoth.conf")
}

#[derive(Debug, PartialEq, Eq)]
pub enum Turn {
    Listening,
    Done,
    NothingSaid,
}

/// Decides when the question after the wake phrase is over, from one voice-activity flag per
/// audio frame.
pub struct Endpointer {
    frame_ms: u32,
    heard: bool,
    quiet_ms: u32,
    total_ms: u32,
}

const END_SILENCE_MS: u32 = 800;
const WAIT_MS: u32 = 5000;
const MAX_MS: u32 = 15000;

impl Endpointer {
    pub fn new(frame_ms: u32) -> Endpointer {
        Endpointer {
            frame_ms,
            heard: false,
            quiet_ms: 0,
            total_ms: 0,
        }
    }

    pub fn push(&mut self, speech: bool) -> Turn {
        self.total_ms += self.frame_ms;
        if speech {
            self.heard = true;
            self.quiet_ms = 0;
        } else {
            self.quiet_ms += self.frame_ms;
        }
        if self.heard && (self.quiet_ms >= END_SILENCE_MS || self.total_ms >= MAX_MS) {
            Turn::Done
        } else if !self.heard && self.total_ms >= WAIT_MS {
            Turn::NothingSaid
        } else {
            Turn::Listening
        }
    }
}

/// The last few seconds of microphone audio. The keyword spotter reports the wake phrase a
/// moment after it was said, so the question starts in this audio, not after the detection.
pub struct PreRoll {
    keep: usize,
    buf: std::collections::VecDeque<f32>,
}

impl PreRoll {
    pub fn new(rate: usize, seconds: f32) -> PreRoll {
        let keep = (rate as f32 * seconds) as usize;
        PreRoll {
            keep,
            buf: std::collections::VecDeque::with_capacity(keep),
        }
    }

    pub fn push(&mut self, samples: &[f32]) {
        self.buf.extend(samples);
        let extra = self.buf.len().saturating_sub(self.keep);
        self.buf.drain(..extra);
    }

    pub fn recent(&self) -> Vec<f32> {
        self.buf.iter().copied().collect()
    }
}

/// The chat request for one spoken question.
pub fn chat_body(cfg: &Config, question: &str) -> Value {
    let (length, max_tokens) = if cfg.detailed {
        ("a few sentences", 300)
    } else {
        ("one or two short sentences", 120)
    };
    let name = &cfg.name;
    json!({
        "model": cfg.model,
        "stream": false,
        "max_tokens": max_tokens,
        // thinking would spend the reply time before a word is spoken
        "chat_template_kwargs": {"enable_thinking": false},
        "messages": [
            {"role": "system", "content": format!("You are {name}, a voice assistant on a phone. The question was spoken and may start with the wake phrase, which you can ignore. Answer in {length} of plain speech.")},
            {"role": "user", "content": question},
        ],
    })
}

/// A one-token request sent at the wake phrase: the language model loads while the question is
/// still being spoken. It uses the real system prompt so a free slot may already hold it.
pub fn warm_body(cfg: &Config) -> Value {
    let mut b = chat_body(cfg, "");
    b["max_tokens"] = json!(1);
    b
}

/// The answer text from a chat response, without a `<think>` block.
pub fn answer(body: &[u8]) -> Option<String> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let text = v["choices"][0]["message"]["content"].as_str()?;
    let text = match text.find("</think>") {
        Some(i) => &text[i + "</think>".len()..],
        None => text,
    };
    Some(text.trim().to_string())
}

/// Text without markdown marks, so the voice does not read out asterisks and hashes.
pub fn spoken(text: &str) -> String {
    text.lines()
        .map(|l| {
            l.trim_start_matches(['#', '-', ' '])
                .replace(['*', '`', '_'], "")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The question without a leading "Hey <name>," that the recording kept: small models answer
/// the name instead of the question.
pub fn without_wake(text: &str) -> &str {
    let Some(rest) = text.get(..3).filter(|h| h.eq_ignore_ascii_case("hey")) else {
        return text;
    };
    let rest = text[rest.len()..].trim_start_matches([',', ' ']);
    let name_end = rest.find(' ').unwrap_or(rest.len());
    match rest[..name_end].strip_suffix([',', '.', '!', '?']) {
        Some(_) => rest[name_end..].trim_start(),
        None => text,
    }
}

const CARD: &str = "thoth";
const VERSION: &str = "v0.9.1";

/// The A2UI messages that put the turn card on Ra: what was heard, then the answer. It starts as
/// "Listening"; [`card_data`] fills it in.
pub fn card() -> Vec<String> {
    vec![
        json!({"version": VERSION, "createSurface": {"surfaceId": CARD,
            "catalogId": "https://a2ui.org/specification/v0_9_1/catalogs/basic/catalog.json"}})
        .to_string(),
        json!({"version": VERSION, "updateComponents": {"surfaceId": CARD, "components": [
            {"id": "root", "component": "Card", "child": "col"},
            {"id": "col", "component": "Column", "children": ["heard", "answer"]},
            {"id": "heard", "component": "Text", "text": {"path": "/heard"}, "variant": "h2"},
            {"id": "answer", "component": "Text", "text": {"path": "/answer"}},
        ]}})
        .to_string(),
        card_data("Listening", ""),
    ]
}

/// The message that shows `heard` and `answer` on the turn card.
pub fn card_data(heard: &str, answer: &str) -> String {
    json!({"version": VERSION, "updateDataModel": {"surfaceId": CARD,
        "value": {"heard": heard, "answer": answer}}})
    .to_string()
}

/// The boost and threshold that made "Hey Pantheon" detectable on the F13 (docs/thoth.md).
const WAKE_TUNING: &str = ":2.0 #0.15";

/// "HEY PANTHEON" in kws-gigaspeech-3.3m's pieces, for when the name cannot be spelled.
const DEFAULT_WAKE: &str = "▁HE Y ▁P ANT HE ON :2.0 #0.15 @HEY_PANTHEON";

/// The phrase to listen for: `WAKE` if set, else "Hey <name>" spelled with the keyword model's
/// `pieces`, else "Hey Pantheon".
pub fn wake(cfg: &Config, pieces: Option<&[(String, f32)]>) -> String {
    cfg.wake
        .clone()
        .or_else(|| wake_for(pieces?, &cfg.name))
        .unwrap_or_else(|| DEFAULT_WAKE.into())
}

/// The wake phrase "Hey <name>" in the keyword model's pieces, as `WAKE` takes it. `None` if the
/// pieces cannot spell the name.
pub fn wake_for(pieces: &[(String, f32)], name: &str) -> Option<String> {
    let name = name.trim().to_uppercase();
    if name.is_empty() {
        return None;
    }
    let p = encode(pieces, &format!("HEY {name}"))?;
    let label = name.split_whitespace().collect::<Vec<_>>().join("_");
    Some(format!("{} {WAKE_TUNING} @HEY_{label}", p.join(" ")))
}

/// Splits `text` into the pieces with the best total score, as sentencepiece's unigram model
/// does; each word starts with "▁". `None` if the pieces cannot spell it.
pub fn encode(pieces: &[(String, f32)], text: &str) -> Option<Vec<String>> {
    let s: String = text.split_whitespace().map(|w| format!("▁{w}")).collect();
    // best[end]: the best total score of a split of s[..end], and its last piece (start, index)
    let mut best: Vec<Option<(f32, usize, usize)>> = vec![None; s.len() + 1];
    best[0] = Some((0.0, 0, 0));
    for start in (0..s.len()).filter(|&i| s.is_char_boundary(i)) {
        let Some((score, _, _)) = best[start] else {
            continue;
        };
        for (k, (p, sc)) in pieces.iter().enumerate() {
            if !p.is_empty() && s[start..].starts_with(p.as_str()) {
                let (end, total) = (start + p.len(), score + sc);
                if best[end].is_none_or(|(b, _, _)| total > b) {
                    best[end] = Some((total, start, k));
                }
            }
        }
    }
    let (mut out, mut end) = (vec![], s.len());
    while end > 0 {
        let (_, start, k) = best[end]?;
        out.push(pieces[k].0.clone());
        end = start;
    }
    out.reverse();
    Some(out)
}

/// The normal pieces of a sentencepiece model file (the keyword model's `bpe.model`) with their
/// scores. Control, unknown and user-defined pieces cannot spell a word, so they are left out.
pub fn bpe_pieces(model: &[u8]) -> Option<Vec<(String, f32)>> {
    let mut out = vec![];
    let mut r = model;
    while !r.is_empty() {
        let (field, wire, value, rest) = proto_field(r)?;
        r = rest;
        if (field, wire) != (1, 2) {
            continue;
        }
        // a piece with no type field is NORMAL (1)
        let (mut piece, mut score, mut kind, mut p) = (None, 0.0, 1, value);
        while !p.is_empty() {
            let (f, w, v, rest) = proto_field(p)?;
            p = rest;
            match (f, w) {
                (1, 2) => piece = Some(String::from_utf8(v.to_vec()).ok()?),
                (2, 5) => score = f32::from_le_bytes(v.try_into().ok()?),
                (3, 0) => kind = varint(v)?.0,
                _ => {}
            }
        }
        if kind == 1 {
            out.push((piece?, score));
        }
    }
    Some(out)
}

fn varint(b: &[u8]) -> Option<(u64, &[u8])> {
    let mut v = 0u64;
    for (i, &x) in b.iter().enumerate().take(10) {
        v |= u64::from(x & 0x7f) << (7 * i);
        if x & 0x80 == 0 {
            return Some((v, &b[i + 1..]));
        }
    }
    None
}

/// One protobuf field: (number, wire type, value bytes, the rest).
fn proto_field(b: &[u8]) -> Option<(u64, u64, &[u8], &[u8])> {
    let (key, b) = varint(b)?;
    let (b, n) = match key & 7 {
        0 => (b, b.len() - varint(b)?.1.len()),
        1 => (b, 8),
        2 => {
            let (n, rest) = varint(b)?;
            (rest, usize::try_from(n).ok()?)
        }
        5 => (b, 4),
        _ => return None,
    };
    Some((key >> 3, key & 7, b.get(..n)?, &b[n..]))
}
