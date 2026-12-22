use a2ui::{Leaf, Surfaces};
use thoth::{card, card_data};

fn texts(s: &Surfaces) -> Vec<(String, String)> {
    s.get("thoth")
        .expect("the card exists")
        .view()
        .blocks
        .iter()
        .flat_map(|b| b.rows.iter().flatten())
        .filter_map(|l| match l {
            Leaf::Text { text, variant, .. } => Some((text.clone(), variant.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn the_card_is_valid_a2ui_and_starts_listening() {
    let mut s = Surfaces::default();
    for line in card() {
        s.apply(&line).expect("Ra accepts every line");
    }
    assert_eq!(
        texts(&s),
        [
            ("Listening".to_string(), "h2".to_string()),
            (String::new(), String::new())
        ]
    );
}

#[test]
fn data_updates_show_the_question_then_the_answer() {
    let mut s = Surfaces::default();
    for line in card() {
        s.apply(&line).unwrap();
    }
    s.apply(&card_data("What is \"Ra\"?", "Thinking")).unwrap();
    assert_eq!(texts(&s)[0].0, "What is \"Ra\"?");
    assert_eq!(texts(&s)[1].0, "Thinking");
    s.apply(&card_data("What is \"Ra\"?", "The sun god."))
        .unwrap();
    assert_eq!(texts(&s)[1].0, "The sun god.");
}

#[test]
fn every_message_is_one_line() {
    assert!(card().iter().all(|l| !l.contains('\n')));
    assert!(!card_data("a\nb", "c\nd").contains('\n'));
}
