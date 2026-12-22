use thoth::{bpe_pieces, encode, wake_for};

fn vocab() -> Vec<(String, f32)> {
    [
        ("▁HE", -5.0),
        ("Y", -4.0),
        ("▁HEY", -20.0),
        ("▁", -3.0),
        ("Z", -6.0),
        ("ER", -4.0),
        ("O", -3.0),
        ("E", -4.5),
        ("R", -4.5),
        ("H", -6.0),
    ]
    .iter()
    .map(|(p, s)| (p.to_string(), *s))
    .collect()
}

#[test]
fn the_split_with_the_best_total_score_wins() {
    // ▁HE + Y scores -9, better than ▁HEY at -20; ER at -4 beats E + R at -9
    assert_eq!(
        encode(&vocab(), "HEY ZERO").unwrap(),
        ["▁HE", "Y", "▁", "Z", "ER", "O"]
    );
}

#[test]
fn a_name_the_pieces_cannot_spell_has_no_wake_phrase() {
    assert_eq!(encode(&vocab(), "HEY ZOË"), None);
    assert_eq!(wake_for(&vocab(), "Zoë"), None);
}

#[test]
fn the_wake_phrase_says_hey_and_the_name() {
    assert_eq!(
        wake_for(&vocab(), "zero").unwrap(),
        "▁HE Y ▁ Z ER O :2.0 #0.15 @HEY_ZERO"
    );
}

#[test]
fn reads_pieces_and_scores_from_a_sentencepiece_model() {
    // ModelProto { pieces: [{piece: "<unk>", score: 0, type: UNKNOWN}, {piece: "▁HE", score: -5}] }
    // and a trainer_spec (field 2) that is skipped
    let mut m = vec![];
    for (piece, score, kind) in [("<unk>", 0f32, Some(2u8)), ("▁HE", -5.0, None)] {
        let mut p = vec![0x0a, piece.len() as u8];
        p.extend(piece.as_bytes());
        p.push(0x15);
        p.extend(score.to_le_bytes());
        if let Some(k) = kind {
            p.extend([0x18, k]);
        }
        m.extend([0x0a, p.len() as u8]);
        m.extend(p);
    }
    m.extend([0x12, 0x02, 0x08, 0x01]);
    assert_eq!(bpe_pieces(&m).unwrap(), [("▁HE".to_string(), -5.0)]);
}

#[test]
fn the_wake_phrase_follows_the_name_unless_wake_is_set() {
    let named = thoth::Config::parse("NAME=Zero");
    assert_eq!(
        thoth::wake(&named, Some(&vocab())),
        "▁HE Y ▁ Z ER O :2.0 #0.15 @HEY_ZERO"
    );
    let set = thoth::Config::parse("NAME=Zero\nWAKE=▁HE Y ▁P ANT HE ON @X");
    assert_eq!(thoth::wake(&set, Some(&vocab())), "▁HE Y ▁P ANT HE ON @X");
    // no model to spell the name with: the phrase PantheonOS ships with
    assert!(thoth::wake(&named, None).ends_with("@HEY_PANTHEON"));
}
