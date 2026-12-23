use gaia::{replies, replies_card};

#[test]
fn the_card_offers_short_and_detailed_and_a_tap_saves_it() {
    let mut s = a2ui::Surfaces::default();
    for line in replies_card() {
        s.apply(&line).unwrap();
    }
    let g = s.get("gaia").unwrap();
    let labels: Vec<_> = g
        .view()
        .blocks
        .iter()
        .flat_map(|b| b.rows.iter().flatten())
        .filter_map(|l| match l {
            a2ui::Leaf::Button { label, .. } => Some(label.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, ["Short", "Detailed"]);
    let tap = |id| g.action(id, "", "t").unwrap().to_string();
    assert_eq!(replies(&tap("short")).as_deref(), Some("short"));
    assert_eq!(replies(&tap("detailed")).as_deref(), Some("detailed"));
    assert_eq!(replies(r#"{"error":"bad line"}"#), None);
}
