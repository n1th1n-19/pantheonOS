use gaia::{card, check, error, saved, set};

fn vocab() -> Vec<(String, f32)> {
    ["▁HE", "Y", "▁", "Z", "ER", "O"]
        .iter()
        .map(|p| (p.to_string(), -1.0))
        .collect()
}

#[test]
fn the_card_shows_the_current_name_in_a_text_field() {
    let mut s = a2ui::Surfaces::default();
    for line in card("Pantheon") {
        s.apply(&line).unwrap();
    }
    let view = s.get("gaia").unwrap().view();
    let fields: Vec<_> = view
        .blocks
        .iter()
        .flat_map(|b| b.rows.iter().flatten())
        .filter_map(|l| match l {
            a2ui::Leaf::TextField { value, .. } => Some(value.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(fields, ["Pantheon"]);
}

#[test]
fn save_carries_the_typed_name() {
    let mut s = a2ui::Surfaces::default();
    for line in card("Pantheon") {
        s.apply(&line).unwrap();
    }
    let surface = s.get_mut("gaia").unwrap();
    surface.input("name", "", serde_json::json!("Zero"));
    let action = surface.action("save", "", "t").unwrap().to_string();
    assert_eq!(saved(&action).as_deref(), Some("Zero"));
    assert_eq!(saved(r#"{"error":"bad line"}"#), None);
}

#[test]
fn a_name_must_be_there_and_be_one_the_wake_phrase_can_say() {
    assert_eq!(check(" Zero ", Some(&vocab())), Ok("Zero".to_string()));
    assert!(check("  ", Some(&vocab())).is_err());
    assert!(check("Zoë", Some(&vocab())).is_err());
    assert!(check(&"Zero".repeat(8), Some(&vocab())).is_err());
    // without the keyword model only the length is checked
    assert_eq!(check("Zoë", None), Ok("Zoë".to_string()));
}

#[test]
fn the_name_replaces_the_old_one_and_keeps_other_settings() {
    assert_eq!(set("", "NAME", "Zero"), "NAME=Zero\n");
    assert_eq!(
        set("SPEAKER=10\nNAME=Pantheon\n", "NAME", "Zero"),
        "SPEAKER=10\nNAME=Zero\n"
    );
}

#[test]
fn a_rejected_name_says_why_on_the_card() {
    let mut s = a2ui::Surfaces::default();
    for line in card("Pantheon") {
        s.apply(&line).unwrap();
    }
    s.apply(&error("Type a name.")).unwrap();
    let texts: Vec<_> = s
        .get("gaia")
        .unwrap()
        .view()
        .blocks
        .iter()
        .flat_map(|b| b.rows.iter().flatten())
        .filter_map(|l| match l {
            a2ui::Leaf::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"Type a name.".to_string()), "{texts:?}");
}
