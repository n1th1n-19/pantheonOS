// One test per file: Slint's platform can be set once per process.

use slint::ComponentHandle;
#[test]
fn the_keyboard_shows_only_while_a_field_is_edited() {
    let mut s = a2ui::Surfaces::default();
    s.apply(r#"{"version":"v0.9.1","createSurface":{"surfaceId":"s","catalogId":"c"}}"#)
        .unwrap();
    s.apply(
        &serde_json::json!({"version":"v0.9.1","updateComponents":{"surfaceId":"s","components":[
            {"id":"root","component":"TextField","label":"Network","value":{"path":"/ssid"}}]}})
        .to_string(),
    )
    .unwrap();
    let view = s.get("s").unwrap().view();
    let (w, h) = (1080, 2408);
    let window = ra::install();
    ra::resize(&window, w as u32, h as u32);
    let ui = ra::Ra::new().unwrap();
    ui.set_blocks(ra::blocks(&view));
    ui.show().unwrap();
    let keys = |ui: &ra::Ra| {
        ui.window().request_redraw();
        let mut frame = vec![ra::Argb(0xff00_0000); w * h];
        ra::render(&window, &mut frame, w);
        frame.iter().filter(|p| p.0 == ra::KEY).count()
    };
    assert_eq!(keys(&ui), 0, "no keyboard before a field is tapped");
    ui.set_editing_id("root".into());
    let shown = keys(&ui);
    assert!(shown > 100_000, "keys drawn while editing, {shown} pixels");
}
