use gaia::{ZoneTap, find_zones, zone_card, zone_matches, zone_of, zone_tap};

fn all() -> Vec<String> {
    [
        "Asia/Kolkata",
        "Asia/Kathmandu",
        "Europe/London",
        "America/New_York",
        "America/Argentina/Buenos_Aires",
        "Etc/UTC",
    ]
    .iter()
    .map(|z| z.to_string())
    .collect()
}

fn show(lines: &[String]) -> (a2ui::Surfaces, Vec<a2ui::Leaf>) {
    let mut s = a2ui::Surfaces::default();
    for line in lines {
        s.apply(line).unwrap();
    }
    let leaves = s
        .get("gaia")
        .unwrap()
        .view()
        .blocks
        .iter()
        .flat_map(|b| b.rows.iter().flatten())
        .cloned()
        .collect();
    (s, leaves)
}

fn labels(leaves: &[a2ui::Leaf]) -> Vec<String> {
    leaves
        .iter()
        .filter_map(|l| match l {
            a2ui::Leaf::Button { label, .. } => Some(label.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_city_finds_its_zone_by_any_part_of_the_name() {
    assert_eq!(find_zones(&all(), "kolk"), ["Asia/Kolkata"]);
    assert_eq!(find_zones(&all(), " new york "), ["America/New_York"]);
    assert_eq!(
        find_zones(&all(), "buenos"),
        ["America/Argentina/Buenos_Aires"]
    );
    assert_eq!(
        find_zones(&all(), "a").len(),
        4,
        "at most four, to fit on the card"
    );
    assert!(find_zones(&all(), "").is_empty());
    assert!(find_zones(&all(), "atlantis").is_empty());
}

#[test]
fn the_card_shows_the_current_zone_and_one_button_per_match() {
    let (_, leaves) = show(&zone_card("Etc/UTC"));
    assert_eq!(labels(&leaves), ["Find"]);
    assert!(
        leaves
            .iter()
            .any(|l| matches!(l, a2ui::Leaf::Text { text, .. } if text == "Now: Etc/UTC"))
    );
    let (_, leaves) = show(
        &[
            zone_card("Etc/UTC"),
            zone_matches("kolk", &["Asia/Kolkata".into()]),
        ]
        .concat(),
    );
    assert_eq!(labels(&leaves), ["Find", "Asia/Kolkata"]);
}

#[test]
fn find_carries_the_typed_city_and_a_match_carries_its_zone() {
    let (mut s, _) = show(&zone_card("Etc/UTC"));
    let g = s.get_mut("gaia").unwrap();
    g.input("city", "", serde_json::json!("kolk"));
    let find = g.action("find", "", "t").unwrap().to_string();
    assert_eq!(zone_tap(&find, &all()), Some(ZoneTap::Find("kolk".into())));

    let (s, _) = show(
        &[
            zone_card("Etc/UTC"),
            zone_matches("kolk", &["Asia/Kolkata".into()]),
        ]
        .concat(),
    );
    let pick = s
        .get("gaia")
        .unwrap()
        .action("zone0", "", "t")
        .unwrap()
        .to_string();
    assert_eq!(
        zone_tap(&pick, &all()),
        Some(ZoneTap::Pick("Asia/Kolkata".into()))
    );
}

#[test]
fn a_zone_that_is_not_installed_is_ignored() {
    let forged = r#"{"action":{"name":"zone","context":{"zone":"../../etc/shadow"}}}"#;
    assert_eq!(zone_tap(forged, &all()), None);
    assert_eq!(zone_tap(r#"{"error":"bad line"}"#, &all()), None);
}

#[test]
fn a_city_with_no_zone_says_so() {
    let (_, leaves) = show(&[zone_card("Etc/UTC"), zone_matches("atlantis", &[])].concat());
    assert!(
        leaves
            .iter()
            .any(|l| matches!(l, a2ui::Leaf::Text { text, .. }
        if text == "No time zone has \"atlantis\" in its name."))
    );
}

#[test]
fn the_current_zone_is_read_from_an_absolute_or_relative_link() {
    assert_eq!(
        zone_of("/usr/share/zoneinfo/Etc/UTC").as_deref(),
        Some("Etc/UTC")
    );
    // timedatectl writes the link relative to /etc
    assert_eq!(
        zone_of("../usr/share/zoneinfo/Asia/Kolkata").as_deref(),
        Some("Asia/Kolkata")
    );
    assert_eq!(zone_of("/etc/somewhere"), None);
}
