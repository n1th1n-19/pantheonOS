//! thoth: listens for the wake phrase, records the question, transcribes it, asks Hermes and speaks
//! the answer. Audio goes through PulseAudio's own `parec` and `pacat`, so this arm64 program needs
//! no audio library from the armhf system.

use sherpa_onnx::{
    GenerationConfig, KeywordSpotter, KeywordSpotterConfig, OfflineRecognizer,
    OfflineRecognizerConfig, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig,
    OfflineTtsVitsModelConfig, SileroVadModelConfig, VadModelConfig, VoiceActivityDetector,
};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::Instant;
use thoth::{
    Config, Endpointer, PreRoll, Turn, answer, bpe_pieces, card, card_data, chat_body, owner_conf,
    spoken, wake, warm_body, without_wake,
};

const RATE: i32 = 16000;
// Silero VAD takes 512-sample windows at 16 kHz
const WINDOW: usize = 512;
const WINDOW_MS: u32 = 32;

struct Voice {
    kws: KeywordSpotter,
    vad: VoiceActivityDetector,
    asr: OfflineRecognizer,
    tts: OfflineTts,
}

/// The turn card on Ra's socket. Ra is optional: when it is not there, Thoth only speaks. The card
/// goes away when this is dropped, because Ra deletes a program's surfaces when it hangs up.
struct Screen(Option<UnixStream>);

impl Screen {
    fn open() -> Screen {
        let path = std::env::var("RA_SOCKET").unwrap_or_else(|_| "/run/ra/ra.sock".into());
        let mut s = Screen(UnixStream::connect(path).ok());
        for line in card() {
            s.send(&line);
        }
        s
    }

    fn send(&mut self, line: &str) {
        if let Some(s) = &mut self.0
            && writeln!(s, "{line}").is_err()
        {
            self.0 = None;
        }
    }
}

fn path(dir: &str, file: &str) -> Option<String> {
    Some(format!("{dir}/{file}"))
}

fn load(cfg: &Config) -> Result<Voice, String> {
    let mut k = KeywordSpotterConfig::default();
    let d = format!("{}/wake", cfg.models);
    k.model_config.transducer.encoder = path(&d, "encoder.onnx");
    k.model_config.transducer.decoder = path(&d, "decoder.onnx");
    k.model_config.transducer.joiner = path(&d, "joiner.onnx");
    k.model_config.tokens = path(&d, "tokens.txt");
    k.model_config.num_threads = 1;
    let pieces = std::fs::read(format!("{d}/bpe.model"))
        .ok()
        .and_then(|m| bpe_pieces(&m));
    let wake = wake(cfg, pieces.as_deref());
    eprintln!("thoth: wake phrase {wake}");
    k.keywords_buf = Some(wake);
    let kws = KeywordSpotter::create(&k).ok_or("keyword spotter did not load")?;

    let s = SileroVadModelConfig {
        model: Some(format!("{}/vad/silero_vad.onnx", cfg.models)),
        threshold: 0.5,
        min_silence_duration: 0.25,
        min_speech_duration: 0.25,
        ..Default::default()
    };
    let v = VadModelConfig {
        silero_vad: s,
        ten_vad: Default::default(),
        sample_rate: RATE,
        num_threads: 1,
        provider: Some("cpu".into()),
        debug: false,
    };
    let vad = VoiceActivityDetector::create(&v, 30.0).ok_or("voice detector did not load")?;

    let mut a = OfflineRecognizerConfig::default();
    let d = format!("{}/stt", cfg.models);
    a.model_config.moonshine.preprocessor = path(&d, "preprocess.onnx");
    a.model_config.moonshine.encoder = path(&d, "encode.int8.onnx");
    a.model_config.moonshine.uncached_decoder = path(&d, "uncached_decode.int8.onnx");
    a.model_config.moonshine.cached_decoder = path(&d, "cached_decode.int8.onnx");
    a.model_config.tokens = path(&d, "tokens.txt");
    a.model_config.num_threads = 4;
    let asr = OfflineRecognizer::create(&a).ok_or("speech recognizer did not load")?;

    let d = format!("{}/tts", cfg.models);
    let t = OfflineTtsConfig {
        model: OfflineTtsModelConfig {
            vits: OfflineTtsVitsModelConfig {
                model: path(&d, "model.onnx"),
                tokens: path(&d, "tokens.txt"),
                data_dir: path(&d, "espeak-ng-data"),
                noise_scale: 0.667,
                noise_scale_w: 0.8,
                length_scale: 1.0,
                ..Default::default()
            },
            num_threads: 4,
            ..Default::default()
        },
        ..Default::default()
    };
    let tts = OfflineTts::create(&t).ok_or("voice did not load")?;
    Ok(Voice { kws, vad, asr, tts })
}

fn listen(source: &str) -> std::io::Result<Child> {
    Command::new("parec")
        .args([
            "-d",
            source,
            "--format=s16le",
            "--rate=16000",
            "--channels=1",
            "--raw",
        ])
        .args(["--latency-msec=100"])
        .stdout(Stdio::piped())
        .spawn()
}

fn window(mic: &mut impl Read) -> Option<Vec<f32>> {
    let mut b = [0u8; WINDOW * 2];
    mic.read_exact(&mut b).ok()?;
    Some(
        b.as_chunks::<2>()
            .0
            .iter()
            .map(|s| i16::from_le_bytes(*s) as f32 / 32768.0)
            .collect(),
    )
}

fn say(voice: &Voice, sink: &str, speaker: i32, text: &str) {
    let g = GenerationConfig {
        sid: speaker,
        speed: 1.0,
        ..Default::default()
    };
    let Some(audio) = voice
        .tts
        .generate_with_config(text, &g, None::<fn(&[f32], f32) -> bool>)
    else {
        eprintln!("thoth: could not make speech for {text:?}");
        return;
    };
    let rate = format!("--rate={}", audio.sample_rate());
    let Ok(mut out) = Command::new("pacat")
        .args([
            "-d",
            sink,
            "--format=float32le",
            &rate,
            "--channels=1",
            "--raw",
        ])
        .stdin(Stdio::piped())
        .spawn()
    else {
        eprintln!("thoth: pacat did not start");
        return;
    };
    let bytes: Vec<u8> = audio
        .samples()
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    if let Some(mut stdin) = out.stdin.take() {
        let _ = stdin.write_all(&bytes);
    }
    let _ = out.wait();
}

fn post(cfg: &Config, token: &str, body: &serde_json::Value) -> Result<Vec<u8>, String> {
    let mut r = ureq::post(format!("{}/v1/chat/completions", cfg.hermes))
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .map_err(|e| e.to_string())?;
    r.body_mut().read_to_vec().map_err(|e| e.to_string())
}

/// Wakes the language model in the background; the answer does not matter.
fn warm(cfg: &Config, token: &str) {
    let (cfg, token) = (cfg.clone(), token.to_string());
    std::thread::spawn(move || {
        if let Err(e) = post(&cfg, &token, &warm_body(&cfg.model, &cfg.name)) {
            eprintln!("thoth: warm-up: {e}");
        }
    });
}

fn ask(cfg: &Config, token: &str, question: &str) -> Result<String, String> {
    let body = post(cfg, token, &chat_body(&cfg.model, &cfg.name, question))?;
    answer(&body).ok_or_else(|| "no answer in the reply".into())
}

/// Records until the question ends and returns only its speech: Moonshine gives back nothing
/// when a second or more of silence comes before the words. `start` is the audio from just
/// before the wake phrase was detected.
fn question(voice: &Voice, start: Vec<f32>, mic: &mut impl Read) -> Option<Vec<f32>> {
    voice.vad.reset();
    let mut speech = Vec::new();
    let mut end = Endpointer::new(WINDOW_MS);
    let mut early = start
        .chunks(WINDOW)
        .map(<[f32]>::to_vec)
        .collect::<Vec<_>>()
        .into_iter();
    loop {
        let w = match early.next() {
            Some(w) => w,
            None => window(mic)?,
        };
        voice.vad.accept_waveform(&w);
        let turn = end.push(voice.vad.detected());
        if turn == Turn::Done {
            voice.vad.flush();
        }
        while let Some(seg) = voice.vad.front() {
            speech.extend_from_slice(seg.samples());
            voice.vad.pop();
        }
        match turn {
            Turn::Listening => {}
            Turn::Done => return Some(speech),
            Turn::NothingSaid => return None,
        }
    }
}

fn main() {
    let home = std::env::var("HOME").unwrap_or_default();
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let cfg = Config::parse(&format!(
        "{}\n{}",
        read("/etc/pantheon/thoth.conf"),
        read(&owner_conf(&home))
    ));
    // shortcut: one token file in the user's config; Anubis takes over tokens in phase 5
    let token = std::fs::read_to_string(format!("{home}/.config/pantheon/hermes-token"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let voice = match load(&cfg) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("thoth: {e} (models in {})", cfg.models);
            std::process::exit(1);
        }
    };
    let debug = std::env::var_os("THOTH_DEBUG").is_some();
    eprintln!("thoth: listening on {}", cfg.source);
    loop {
        let Ok(mut rec) = listen(&cfg.source) else {
            eprintln!("thoth: parec did not start");
            std::process::exit(1);
        };
        let mut mic = rec.stdout.take().expect("piped stdout");
        let wake = voice.kws.create_stream();
        let mut recent = PreRoll::new(RATE as usize, 3.0);
        let (mut peak, mut n) = (0f32, 0u32);
        let mut screen = None;
        let heard = loop {
            let Some(w) = window(&mut mic) else {
                break None;
            };
            if debug {
                peak = w.iter().fold(peak, |m, s| m.max(s.abs()));
                n += 1;
                if n * WINDOW_MS >= 2000 {
                    eprintln!("thoth: microphone peak {peak:.3}");
                    (peak, n) = (0.0, 0);
                }
            }
            recent.push(&w);
            wake.accept_waveform(RATE, &w);
            while voice.kws.is_ready(&wake) {
                voice.kws.decode(&wake);
            }
            if let Some(r) = voice.kws.get_result(&wake)
                && !r.keyword.is_empty()
            {
                eprintln!("thoth: heard {:?}", r.keyword);
                warm(&cfg, &token);
                screen = Some(Screen::open());
                break question(&voice, recent.recent(), &mut mic);
            }
        };
        // the speaker must not be heard as the next question
        let _ = rec.kill();
        let _ = rec.wait();
        let (Some(audio), Some(mut screen)) = (heard, screen) else {
            continue;
        };
        if debug {
            sherpa_onnx::write("/tmp/thoth-question.wav", &audio, RATE);
        }
        let t = Instant::now();
        let s = voice.asr.create_stream();
        s.accept_waveform(RATE, &audio);
        voice.asr.decode(&s);
        let text = s
            .get_result()
            .map(|r| r.text.trim().to_string())
            .unwrap_or_default();
        eprintln!(
            "thoth: question {text:?} ({:.1} s to text)",
            t.elapsed().as_secs_f32()
        );
        if without_wake(&text).is_empty() {
            continue;
        }
        screen.send(&card_data(without_wake(&text), "Thinking"));
        let reply = match ask(&cfg, &token, without_wake(&text)) {
            Ok(a) => spoken(&a),
            Err(e) => {
                eprintln!("thoth: Hermes: {e}");
                "Sorry, I could not reach the language model.".into()
            }
        };
        eprintln!(
            "thoth: answer {reply:?} ({:.1} s after the question)",
            t.elapsed().as_secs_f32()
        );
        screen.send(&card_data(without_wake(&text), &reply));
        say(&voice, &cfg.sink, cfg.speaker, &reply);
        eprintln!(
            "thoth: spoken ({:.1} s after the question)",
            t.elapsed().as_secs_f32()
        );
    }
}
