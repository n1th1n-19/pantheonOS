use thoth::{Config, Endpointer, PreRoll, Turn, answer, chat_body, spoken, without_wake};

fn cfg(model: &str, name: &str) -> Config {
    Config::parse(&format!("MODEL={model}\nNAME={name}"))
}

#[test]
fn a_pause_after_speech_ends_the_turn() {
    let mut e = Endpointer::new(100);
    for _ in 0..10 {
        assert_eq!(e.push(true), Turn::Listening);
    }
    for _ in 0..7 {
        assert_eq!(e.push(false), Turn::Listening);
    }
    assert_eq!(e.push(false), Turn::Done);
}

#[test]
fn a_short_pause_mid_sentence_keeps_listening() {
    let mut e = Endpointer::new(100);
    e.push(true);
    for _ in 0..5 {
        e.push(false);
    }
    assert_eq!(e.push(true), Turn::Listening);
    for _ in 0..7 {
        assert_eq!(e.push(false), Turn::Listening);
    }
}

#[test]
fn silence_after_the_wake_phrase_gives_up() {
    let mut e = Endpointer::new(100);
    for _ in 0..49 {
        assert_eq!(e.push(false), Turn::Listening);
    }
    assert_eq!(e.push(false), Turn::NothingSaid);
}

#[test]
fn endless_speech_is_cut_at_fifteen_seconds() {
    let mut e = Endpointer::new(100);
    for _ in 0..149 {
        assert_eq!(e.push(true), Turn::Listening);
    }
    assert_eq!(e.push(true), Turn::Done);
}

#[test]
fn asks_hermes_for_a_short_spoken_answer() {
    let b = chat_body(
        &cfg("qwen3.5-0.8b", "Pantheon"),
        "what is the capital of Spain",
    );
    assert_eq!(b["model"], "qwen3.5-0.8b");
    assert_eq!(b["stream"], false);
    assert_eq!(b["messages"][0]["role"], "system");
    assert_eq!(b["messages"][1]["role"], "user");
    assert_eq!(b["messages"][1]["content"], "what is the capital of Spain");
}

#[test]
fn reads_the_answer_and_drops_thinking() {
    let body = br#"{"choices":[{"message":{"role":"assistant","content":"<think>easy</think>\n\nMadrid."}}]}"#;
    assert_eq!(answer(body).as_deref(), Some("Madrid."));
    assert_eq!(answer(b"not json"), None);
    assert_eq!(answer(br#"{"choices":[]}"#), None);
}

#[test]
fn markdown_is_not_read_aloud() {
    assert_eq!(
        spoken("**Madrid** is the `capital`.\n# Note\n- one"),
        "Madrid is the capital.\nNote\none"
    );
}

#[test]
fn config_has_generic_defaults_and_reads_key_values() {
    let d = Config::parse("");
    assert_eq!(d.source, "@DEFAULT_SOURCE@");
    assert_eq!(d.sink, "@DEFAULT_SINK@");
    assert_eq!(d.hermes, "http://127.0.0.1:8081");
    let c = Config::parse("# f13\nSOURCE=source.droid\nSINK=sink.primary-out\nMODEL=lfm2.5-1.2b\n");
    assert_eq!(c.source, "source.droid");
    assert_eq!(c.sink, "sink.primary-out");
    assert_eq!(c.model, "lfm2.5-1.2b");
}

#[test]
fn spoken_answers_are_short_and_skip_thinking() {
    let b = chat_body(&cfg("qwen3.5-0.8b", "Pantheon"), "hi");
    assert_eq!(b["max_tokens"], 120);
    assert_eq!(b["chat_template_kwargs"]["enable_thinking"], false);
}

#[test]
fn keeps_the_last_seconds_so_the_question_is_not_cut() {
    // 10 samples per second keeps the numbers readable
    let mut p = PreRoll::new(10, 3.0);
    p.push(&(0..25).map(|i| i as f32).collect::<Vec<_>>());
    p.push(&(25..40).map(|i| i as f32).collect::<Vec<_>>());
    assert_eq!(p.recent(), (10..40).map(|i| i as f32).collect::<Vec<_>>());
}

#[test]
fn the_model_knows_a_question_may_start_with_the_wake_phrase() {
    let b = chat_body(&cfg("m", "Pantheon"), "Hey, Pandhien, what time is it?");
    assert!(
        b["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("wake phrase")
    );
}

#[test]
fn the_wake_phrase_is_not_sent_to_the_model() {
    assert_eq!(
        without_wake("Hey, Pantheon, what is the capital of Spain?"),
        "what is the capital of Spain?"
    );
    assert_eq!(
        without_wake("Hey Pandhian, what time is it?"),
        "what time is it?"
    );
    assert_eq!(
        without_wake("Hey Pantheon. Tell me a joke."),
        "Tell me a joke."
    );
    // no wake phrase, or no break after it: unchanged
    assert_eq!(
        without_wake("What is the capital of Spain?"),
        "What is the capital of Spain?"
    );
    assert_eq!(without_wake("Hey what is up"), "Hey what is up");
}

#[test]
fn the_wake_phrase_and_voice_are_settings_with_defaults() {
    let d = Config::parse("");
    assert_eq!(d.wake, None);
    assert_eq!(
        thoth::wake(&d, None),
        "▁HE Y ▁P ANT HE ON :2.0 #0.15 @HEY_PANTHEON"
    );
    assert_eq!(d.speaker, 100);
    let c = Config::parse("WAKE=▁O K ▁P ANT HE ON @OK_PANTHEON\nSPEAKER=10\n");
    assert_eq!(c.wake.as_deref(), Some("▁O K ▁P ANT HE ON @OK_PANTHEON"));
    assert_eq!(c.speaker, 10);
    assert_eq!(Config::parse("SPEAKER=x").speaker, 100);
}

#[test]
fn the_warm_up_loads_the_model_and_caches_the_system_prompt() {
    let w = thoth::warm_body(&cfg("m", "Zero"));
    let c = chat_body(&cfg("m", "Zero"), "what time is it");
    assert_eq!(w["model"], "m");
    assert_eq!(w["max_tokens"], 1);
    // same start as the real question, so the server reuses it from its cache
    assert_eq!(w["messages"][0], c["messages"][0]);
    assert_eq!(w["chat_template_kwargs"], c["chat_template_kwargs"]);
}

#[test]
fn the_assistant_answers_to_the_name_the_owner_gave_it() {
    assert_eq!(Config::parse("").name, "Pantheon");
    assert_eq!(Config::parse("NAME=Zero").name, "Zero");
    let b = chat_body(&cfg("m", "Zero"), "what is your name");
    let system = b["messages"][0]["content"].as_str().unwrap();
    assert!(system.starts_with("You are Zero, "), "{system}");
}

#[test]
fn the_owners_settings_come_after_the_phones_and_win() {
    let c = Config::parse("NAME=Pantheon\nSPEAKER=10\nNAME=Zero\n");
    assert_eq!((c.name.as_str(), c.speaker), ("Zero", 10));
    assert_eq!(
        thoth::owner_conf("/home/p"),
        "/home/p/.config/pantheon/thoth.conf"
    );
}

#[test]
fn the_owner_can_ask_for_detailed_replies() {
    let short = chat_body(&Config::parse(""), "why is the sky blue");
    let long = chat_body(&Config::parse("REPLIES=detailed"), "why is the sky blue");
    let system = |b: &serde_json::Value| b["messages"][0]["content"].as_str().unwrap().to_string();
    assert!(system(&short).contains("one or two short sentences"));
    assert!(system(&long).contains("a few sentences"));
    assert!(long["max_tokens"].as_u64() > short["max_tokens"].as_u64());
    assert!(!Config::parse("REPLIES=short").detailed);
    assert!(Config::parse("REPLIES=detailed").detailed);
}
