use a2ui::{Block, Leaf, Surfaces};
use serde_json::json;

const CREATE: &str = r#"{"version":"v0.9.1","createSurface":{"surfaceId":"card","catalogId":"https://a2ui.org/specification/v0_9_1/catalogs/basic/catalog.json"}}"#;

fn feed(s: &mut Surfaces, lines: &[serde_json::Value]) {
    for l in lines {
        s.apply(&l.to_string())
            .unwrap_or_else(|e| panic!("{l}: {e}"));
    }
}

fn profile() -> Surfaces {
    let mut s = Surfaces::default();
    s.apply(CREATE).unwrap();
    feed(
        &mut s,
        &[
            json!({"version":"v0.9.1","updateComponents":{"surfaceId":"card","components":[
                {"id":"root","component":"Column","children":["name","email","save"]},
                {"id":"name","component":"Text","text":{"path":"/user/name"},"variant":"h2"},
                {"id":"email","component":"TextField","label":"Email","value":{"path":"/user/email"}},
                {"id":"save_label","component":"Text","text":"Save"},
                {"id":"save","component":"Button","child":"save_label","variant":"primary",
                 "action":{"event":{"name":"saveProfile","context":{"email":{"path":"/user/email"}}}}}
            ]}}),
            json!({"version":"v0.9.1","updateDataModel":{"surfaceId":"card","path":"/user",
                "value":{"name":"Jane Doe","email":"jane@example.com"}}}),
        ],
    );
    s
}

#[test]
fn spec_example_becomes_one_block_of_rows() {
    let s = profile();
    let v = s.get("card").unwrap().view();
    assert_eq!(
        v.blocks,
        vec![Block {
            card: false,
            rows: vec![
                vec![Leaf::Text {
                    id: "name".into(),
                    text: "Jane Doe".into(),
                    variant: "h2".into()
                }],
                vec![Leaf::TextField {
                    id: "email".into(),
                    scope: String::new(),
                    label: "Email".into(),
                    value: "jane@example.com".into()
                }],
                vec![Leaf::Button {
                    id: "save".into(),
                    scope: String::new(),
                    label: "Save".into(),
                    primary: true
                }],
            ],
        }]
    );
}

#[test]
fn data_updates_change_the_view() {
    let mut s = profile();
    s.apply(&json!({"version":"v0.9.1","updateDataModel":{"surfaceId":"card","path":"/user/name","value":"Ada"}}).to_string())
        .unwrap();
    let v = s.get("card").unwrap().view();
    assert_eq!(
        v.blocks[0].rows[0][0],
        Leaf::Text {
            id: "name".into(),
            text: "Ada".into(),
            variant: "h2".into()
        }
    );
}

#[test]
fn a_tap_becomes_an_action_with_its_context_resolved() {
    let s = profile();
    let a = s
        .get("card")
        .unwrap()
        .action("save", "", "2026-12-22T10:00:00Z")
        .unwrap();
    assert_eq!(
        a,
        json!({"version":"v0.9.1","action":{"name":"saveProfile","surfaceId":"card","sourceComponentId":"save",
            "timestamp":"2026-12-22T10:00:00Z","context":{"email":"jane@example.com"}}})
    );
}

#[test]
fn typing_writes_back_to_the_bound_path() {
    let mut s = profile();
    let surface = s.get_mut("card").unwrap();
    surface.input("email", "", json!("ada@example.com"));
    let a = surface.action("save", "", "t").unwrap();
    assert_eq!(a["action"]["context"]["email"], "ada@example.com");
}

#[test]
fn cards_become_their_own_blocks_and_rows_stay_side_by_side() {
    let mut s = Surfaces::default();
    s.apply(CREATE).unwrap();
    feed(
        &mut s,
        &[
            json!({"version":"v0.9.1","updateComponents":{"surfaceId":"card","components":[
                {"id":"root","component":"Column","children":["title","c"]},
                {"id":"title","component":"Text","text":"Today"},
                {"id":"c","component":"Card","child":"r"},
                {"id":"r","component":"Row","children":["a","b"]},
                {"id":"a","component":"Text","text":"9:00"},
                {"id":"b","component":"Text","text":"Standup"}
            ]}}),
        ],
    );
    let v = s.get("card").unwrap().view();
    assert_eq!(v.blocks.len(), 2);
    assert!(!v.blocks[0].card);
    assert!(v.blocks[1].card);
    assert_eq!(v.blocks[1].rows.len(), 1);
    assert_eq!(v.blocks[1].rows[0].len(), 2);
}

#[test]
fn templates_repeat_for_each_item_with_relative_paths() {
    let mut s = Surfaces::default();
    s.apply(CREATE).unwrap();
    feed(
        &mut s,
        &[
            json!({"version":"v0.9.1","updateComponents":{"surfaceId":"card","components":[
                {"id":"root","component":"List","children":{"path":"/todo","componentId":"item"}},
                {"id":"item","component":"CheckBox","label":{"path":"title"},"value":{"path":"done"}}
            ]}}),
            json!({"version":"v0.9.1","updateDataModel":{"surfaceId":"card","value":{"todo":[
                {"title":"Milk","done":false},{"title":"Bread","done":true}]}}}),
        ],
    );
    let surface = s.get_mut("card").unwrap();
    let rows = surface.view().blocks[0].rows.clone();
    assert_eq!(
        rows,
        vec![
            vec![Leaf::CheckBox {
                id: "item".into(),
                scope: "/todo/0".into(),
                label: "Milk".into(),
                checked: false
            }],
            vec![Leaf::CheckBox {
                id: "item".into(),
                scope: "/todo/1".into(),
                label: "Bread".into(),
                checked: true
            }],
        ]
    );
    surface.input("item", "/todo/0", json!(true));
    assert!(matches!(
        surface.view().blocks[0].rows[0][0],
        Leaf::CheckBox { checked: true, .. }
    ));
}

#[test]
fn components_can_arrive_before_their_children() {
    let mut s = Surfaces::default();
    s.apply(CREATE).unwrap();
    feed(
        &mut s,
        &[
            json!({"version":"v0.9.1","updateComponents":{"surfaceId":"card","components":[
            {"id":"root","component":"Column","children":["later"]}]}}),
        ],
    );
    assert!(
        s.get("card")
            .unwrap()
            .view()
            .blocks
            .iter()
            .all(|b| b.rows.is_empty())
    );
    feed(
        &mut s,
        &[
            json!({"version":"v0.9.1","updateComponents":{"surfaceId":"card","components":[
            {"id":"later","component":"Text","text":"hi"}]}}),
        ],
    );
    assert_eq!(s.get("card").unwrap().view().blocks[0].rows.len(), 1);
}

#[test]
fn a_component_that_contains_itself_is_drawn_once() {
    let mut s = Surfaces::default();
    s.apply(CREATE).unwrap();
    feed(
        &mut s,
        &[
            json!({"version":"v0.9.1","updateComponents":{"surfaceId":"card","components":[
            {"id":"root","component":"Column","children":["loop","t"]},
            {"id":"loop","component":"Column","children":["root","loop"]},
            {"id":"t","component":"Text","text":"ok"}]}}),
        ],
    );
    let v = s.get("card").unwrap().view();
    let leaves: usize = v.blocks.iter().flat_map(|b| &b.rows).map(Vec::len).sum();
    assert_eq!(leaves, 1);
}

#[test]
fn unknown_components_are_skipped() {
    let mut s = Surfaces::default();
    s.apply(CREATE).unwrap();
    feed(
        &mut s,
        &[
            json!({"version":"v0.9.1","updateComponents":{"surfaceId":"card","components":[
            {"id":"root","component":"Column","children":["x","t"]},
            {"id":"x","component":"Html","html":"<script>"},
            {"id":"t","component":"Text","text":"ok"}]}}),
        ],
    );
    assert_eq!(s.get("card").unwrap().view().blocks[0].rows.len(), 1);
}

#[test]
fn rejects_malformed_and_out_of_order_messages() {
    let mut s = Surfaces::default();
    assert!(s.apply("not json").is_err());
    assert!(s.apply(r#"{"version":"v0.9.1"}"#).is_err());
    assert!(
        s.apply(r#"{"version":"v0.8","createSurface":{"surfaceId":"a","catalogId":"c"}}"#)
            .is_err()
    );
    // updates need the surface first
    assert!(
        s.apply(r#"{"version":"v0.9.1","updateComponents":{"surfaceId":"nope","components":[]}}"#)
            .is_err()
    );
    s.apply(CREATE).unwrap();
    assert!(s.apply(CREATE).is_err(), "a surface is created once");
    s.apply(r#"{"version":"v0.9.1","deleteSurface":{"surfaceId":"card"}}"#)
        .unwrap();
    assert!(s.get("card").is_none());
    s.apply(CREATE).unwrap();
}

#[test]
fn refuses_more_components_than_a_phone_should_draw() {
    let mut s = Surfaces::default();
    s.apply(CREATE).unwrap();
    let many: Vec<_> = (0..a2ui::MAX_COMPONENTS + 1)
        .map(|i| json!({"id":format!("t{i}"),"component":"Text","text":"x"}))
        .collect();
    let msg = json!({"version":"v0.9.1","updateComponents":{"surfaceId":"card","components":many}});
    assert!(s.apply(&msg.to_string()).is_err());
}

#[test]
fn data_pointers_follow_rfc_6901_escapes() {
    let mut s = Surfaces::default();
    s.apply(CREATE).unwrap();
    feed(
        &mut s,
        &[
            json!({"version":"v0.9.1","updateComponents":{"surfaceId":"card","components":[
                {"id":"root","component":"Text","text":{"path":"/a~1b/c~0d"}}]}}),
            json!({"version":"v0.9.1","updateDataModel":{"surfaceId":"card","path":"/a~1b/c~0d","value":"slash and tilde"}}),
        ],
    );
    assert!(
        matches!(&s.get("card").unwrap().view().blocks[0].rows[0][0], Leaf::Text { text, .. } if text == "slash and tilde")
    );
}

#[test]
fn shared_children_cannot_multiply_without_end() {
    // each level holds the next 20 times: 20^15 leaves within the depth limit, without a budget
    let mut s = Surfaces::default();
    s.apply(CREATE).unwrap();
    let mut comps: Vec<_> = (0..15)
        .map(|i| {
            json!({"id": if i == 0 { "root".to_string() } else { format!("l{i}") },
            "component": if i % 2 == 0 { "Column" } else { "Row" },
            "children": vec![format!("l{}", i + 1); 20]})
        })
        .collect();
    comps.push(json!({"id":"l15","component":"Text","text":"x"}));
    s.apply(
        &json!({"version":"v0.9.1","updateComponents":{"surfaceId":"card","components":comps}})
            .to_string(),
    )
    .unwrap();
    let t = std::time::Instant::now();
    let v = s.get("card").unwrap().view();
    assert!(t.elapsed() < std::time::Duration::from_secs(1));
    let leaves: usize = v.blocks.iter().flat_map(|b| &b.rows).map(Vec::len).sum();
    assert!(leaves > 0 && leaves <= a2ui::MAX_VISITS);
}
