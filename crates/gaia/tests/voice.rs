use gaia::{Pick, VOICES, chosen, picked, set, voice_card};

fn surface(speaker: i32) -> a2ui::Surfaces {
    let mut s = a2ui::Surfaces::default();
    for line in voice_card(speaker) {
        s.apply(&line).unwrap();
    }
    s
}

fn leaves(s: &a2ui::Surfaces) -> Vec<a2ui::Leaf> {
    let view = s.get("gaia").unwrap().view();
    view.blocks
        .iter()
        .flat_map(|b| b.rows.iter().flatten())
        .cloned()
        .collect()
}

#[test]
fn the_card_offers_each_voice_and_says_which_is_picked() {
    let all = leaves(&surface(100));
    let buttons: Vec<_> = all
        .iter()
        .filter_map(|l| match l {
            a2ui::Leaf::Button { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        buttons,
        ["Voice 1", "Voice 2", "Voice 3", "Voice 4", "Save"]
    );
    assert_eq!(VOICES.len(), 4);
    assert!(
        all.iter()
            .any(|l| matches!(l, a2ui::Leaf::Text { text, .. } if text == "Voice 4 is picked."))
    );
}

#[test]
fn tapping_a_voice_tries_it_and_save_carries_the_picked_one() {
    let mut s = surface(100);
    let g = s.get_mut("gaia").unwrap();
    let tried = g.action("voice1", "", "t").unwrap().to_string();
    assert_eq!(picked(&tried), Some(Pick::Try(VOICES[1])));

    s.apply(&chosen(VOICES[1])).unwrap();
    assert!(
        leaves(&s)
            .iter()
            .any(|l| matches!(l, a2ui::Leaf::Text { text, .. } if text == "Voice 2 is picked."))
    );
    let saved = s
        .get("gaia")
        .unwrap()
        .action("save", "", "t")
        .unwrap()
        .to_string();
    assert_eq!(picked(&saved), Some(Pick::Save(VOICES[1])));
    assert_eq!(picked(r#"{"error":"bad line"}"#), None);
}

#[test]
fn a_speaker_outside_the_list_is_named_by_number() {
    assert!(
        leaves(&surface(7))
            .iter()
            .any(|l| matches!(l, a2ui::Leaf::Text { text, .. } if text == "Speaker 7 is picked."))
    );
}

#[test]
fn a_setting_replaces_its_old_line_and_keeps_the_others() {
    assert_eq!(
        set("NAME=Zero\nSPEAKER=10\n", "SPEAKER", "50"),
        "NAME=Zero\nSPEAKER=50\n"
    );
    assert_eq!(set("NAMES=x\n", "NAME", "Zero"), "NAMES=x\nNAME=Zero\n");
}
