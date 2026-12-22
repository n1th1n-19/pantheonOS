use ra::{Hub, Lines};

fn create(id: &str) -> String {
    format!(r#"{{"version":"v0.9.1","createSurface":{{"surfaceId":"{id}","catalogId":"c"}}}}"#)
}

fn text(id: &str, t: &str) -> String {
    format!(
        r#"{{"version":"v0.9.1","updateComponents":{{"surfaceId":"{id}","components":[{{"id":"root","component":"Text","text":"{t}"}}]}}}}"#
    )
}

fn delete(id: &str) -> String {
    format!(r#"{{"version":"v0.9.1","deleteSurface":{{"surfaceId":"{id}"}}}}"#)
}

#[test]
fn the_newest_surface_is_shown_and_its_creator_owns_it() {
    let mut h = Hub::default();
    assert_eq!(h.shown(), None);
    h.apply(1, &create("a")).unwrap();
    h.apply(2, &create("b")).unwrap();
    assert_eq!(h.shown(), Some("b"));
    assert_eq!(h.owner("a"), Some(1));
    assert_eq!(h.owner("b"), Some(2));
}

#[test]
fn only_the_owner_may_change_or_delete_a_surface() {
    let mut h = Hub::default();
    h.apply(1, &create("a")).unwrap();
    assert!(h.apply(2, &text("a", "spoof")).is_err());
    assert!(h.apply(2, &delete("a")).is_err());
    assert!(h.get("a").unwrap().view().blocks.is_empty(), "unchanged");
    h.apply(1, &text("a", "mine")).unwrap();
    assert_eq!(h.get("a").unwrap().view().blocks.len(), 1);
}

#[test]
fn deleting_the_shown_surface_shows_the_one_before() {
    let mut h = Hub::default();
    h.apply(1, &create("a")).unwrap();
    h.apply(1, &create("b")).unwrap();
    h.apply(1, &delete("b")).unwrap();
    assert_eq!(h.shown(), Some("a"));
    assert_eq!(h.owner("b"), None);
}

#[test]
fn a_client_that_leaves_takes_its_surfaces_with_it() {
    let mut h = Hub::default();
    h.apply(1, &create("a")).unwrap();
    h.apply(2, &create("b")).unwrap();
    h.leave(2);
    assert_eq!(h.shown(), Some("a"));
    assert!(h.get("b").is_none());
}

#[test]
fn a_bad_message_changes_nothing() {
    let mut h = Hub::default();
    assert!(h.apply(1, "not json").is_err());
    assert!(h.apply(1, &text("ghost", "x")).is_err());
    assert_eq!(h.shown(), None);
}

#[test]
fn lines_are_split_across_reads_and_blank_lines_skipped() {
    let mut l = Lines::default();
    assert_eq!(l.push(b"ab").unwrap(), Vec::<String>::new());
    assert_eq!(l.push(b"c\n\nde\nf").unwrap(), vec!["abc", "de"]);
    assert_eq!(l.push(b"\n").unwrap(), vec!["f"]);
}

#[test]
fn a_line_longer_than_an_a2ui_message_is_refused() {
    let mut l = Lines::default();
    let big = vec![b'x'; a2ui::MAX_MESSAGE + 1];
    assert!(l.push(&big).is_err());
}
