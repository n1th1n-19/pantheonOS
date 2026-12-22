use slint::Model;

fn view(lines: &[serde_json::Value]) -> a2ui::View {
    let mut s = a2ui::Surfaces::default();
    s.apply(r#"{"version":"v0.9.1","createSurface":{"surfaceId":"s","catalogId":"c"}}"#)
        .unwrap();
    for l in lines {
        s.apply(&l.to_string()).unwrap();
    }
    s.get("s").unwrap().view()
}

#[test]
fn a_surface_becomes_slint_blocks_rows_and_leaves() {
    let v = view(&[
        serde_json::json!({"version":"v0.9.1","updateComponents":{"surfaceId":"s","components":[
            {"id":"root","component":"Column","children":["t","c"]},
            {"id":"t","component":"Text","text":"Today","variant":"h1"},
            {"id":"c","component":"Card","child":"r"},
            {"id":"r","component":"Row","children":["done","go","vol"]},
            {"id":"done","component":"CheckBox","label":"Milk","value":true},
            {"id":"go_l","component":"Text","text":"Go"},
            {"id":"go","component":"Button","child":"go_l","variant":"primary"},
            {"id":"vol","component":"Slider","value":30,"min":0,"max":60}
        ]}}),
    ]);
    let blocks = ra::blocks(&v);
    assert_eq!(blocks.row_count(), 2);
    let plain = blocks.row_data(0).unwrap();
    assert!(!plain.card);
    let title = plain.rows.row_data(0).unwrap().leaves.row_data(0).unwrap();
    assert_eq!(
        (
            title.kind.as_str(),
            title.text.as_str(),
            title.variant.as_str()
        ),
        ("text", "Today", "h1")
    );

    let card = blocks.row_data(1).unwrap();
    assert!(card.card);
    let leaves = card.rows.row_data(0).unwrap().leaves;
    let kinds: Vec<String> = leaves.iter().map(|l| l.kind.to_string()).collect();
    assert_eq!(kinds, ["checkbox", "button", "slider"]);
    let check = leaves.row_data(0).unwrap();
    assert!(check.checked);
    assert_eq!(check.text, "Milk");
    let button = leaves.row_data(1).unwrap();
    assert!(button.primary);
    assert_eq!((button.id.as_str(), button.text.as_str()), ("go", "Go"));
    let slider = leaves.row_data(2).unwrap();
    assert_eq!((slider.number, slider.min, slider.max), (30.0, 0.0, 60.0));
}

fn slider_view(v: f64) -> a2ui::View {
    view(&[
        serde_json::json!({"version":"v0.9.1","updateComponents":{"surfaceId":"s","components":[
            {"id":"root","component":"Column","children":["vol","t"]},
            {"id":"vol","component":"Slider","value":{"path":"/v"},"min":0,"max":100},
            {"id":"t","component":"Text","text":{"path":"/v"}}]}}),
        serde_json::json!({"version":"v0.9.1","updateDataModel":{"surfaceId":"s","path":"/v","value":v}}),
    ])
}

#[test]
fn same_shape_updates_the_widgets_in_place() {
    // replacing the model would rebuild every widget and drop a drag in progress
    let model = ra::blocks(&slider_view(10.0));
    let leaves = model.row_data(0).unwrap().rows.row_data(0).unwrap().leaves;
    assert!(ra::refresh(&model, &slider_view(55.0)));
    assert_eq!(
        leaves.row_data(0).unwrap().number,
        55.0,
        "the old leaf model sees the new value"
    );
    let text = model
        .row_data(0)
        .unwrap()
        .rows
        .row_data(1)
        .unwrap()
        .leaves
        .row_data(0)
        .unwrap();
    assert_eq!(text.text, "55.0");
}

#[test]
fn a_new_shape_needs_a_new_model() {
    let model = ra::blocks(&slider_view(10.0));
    let other = view(&[
        serde_json::json!({"version":"v0.9.1","updateComponents":{"surfaceId":"s","components":[
        {"id":"root","component":"Text","text":"only text"}]}}),
    ]);
    assert!(!ra::refresh(&model, &other));
}
