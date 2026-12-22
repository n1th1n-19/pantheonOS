#[test]
fn shows_the_last_surface_created_and_reports_bad_lines() {
    let text = r#"{"version":"v0.9.1","createSurface":{"surfaceId":"a","catalogId":"c"}}
not json

{"version":"v0.9.1","createSurface":{"surfaceId":"b","catalogId":"c"}}
{"version":"v0.9.1","updateComponents":{"surfaceId":"b","components":[{"id":"root","component":"Text","text":"hi"}]}}
"#;
    let (surfaces, shown, errors) = ra::load(text);
    assert_eq!(shown.as_deref(), Some("b"));
    assert_eq!(surfaces.get("b").unwrap().view().blocks.len(), 1);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].starts_with("line 2:"), "{errors:?}");
}
