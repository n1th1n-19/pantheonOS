//! Gaia: first-run setup. Its steps are A2UI surfaces on Ra.

use serde_json::{Value, json};

const VERSION: &str = "v0.9.1";
const SURFACE: &str = "gaia";
/// Longer names make a wake phrase that is tiring to say.
const MAX_NAME: usize = 24;

/// The "Name your assistant" card, as A2UI lines for Ra's socket.
pub fn card(name: &str) -> Vec<String> {
    let components = json!([
        {"id": "root", "component": "Card", "child": "col"},
        {"id": "col", "component": "Column", "children": ["title", "hint", "name", "error", "save"]},
        {"id": "title", "component": "Text", "text": "Name your assistant", "variant": "h2"},
        {"id": "hint", "component": "Text", "text": "You wake it by saying \"Hey\" and its name.", "variant": "caption"},
        {"id": "name", "component": "TextField", "label": "Name", "value": {"path": "/name"}},
        {"id": "error", "component": "Text", "text": {"path": "/error"}},
        {"id": "save_label", "component": "Text", "text": "Save"},
        {"id": "save", "component": "Button", "child": "save_label", "variant": "primary",
         "action": {"event": {"name": "save", "context": {"name": {"path": "/name"}}}}},
    ]);
    lines(components, json!({"name": name, "error": ""}))
}

/// Ra's lines for a Gaia card: the surface, its components and its data.
fn lines(components: Value, data: Value) -> Vec<String> {
    [
        json!({"version": VERSION, "createSurface": {"surfaceId": SURFACE,
            "catalogId": "https://a2ui.org/specification/v0_9_1/catalogs/basic/catalog.json"}}),
        json!({"version": VERSION, "updateComponents": {"surfaceId": SURFACE, "components": components}}),
        json!({"version": VERSION, "updateDataModel": {"surfaceId": SURFACE, "value": data}}),
    ]
    .iter()
    .map(Value::to_string)
    .collect()
}

/// The name in a Save action from Ra; `None` for any other line.
pub fn saved(line: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line).ok()?;
    let a = v.get("action")?;
    (a["name"] == "save").then(|| a["context"]["name"].as_str().map(String::from))?
}

/// The trimmed name, or what to tell the owner. With the keyword model's `pieces`, the name must
/// be one the wake phrase can say.
pub fn check(name: &str, pieces: Option<&[(String, f32)]>) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Type a name.".into());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!("Use a name of {MAX_NAME} letters or fewer."));
    }
    if let Some(p) = pieces
        && thoth::wake_for(p, name).is_none()
    {
        return Err("Use the letters A to Z.".into());
    }
    Ok(name.to_string())
}

/// `conf` (Thoth's `KEY=VALUE` lines) with `key` set to `value`.
pub fn set(conf: &str, key: &str, value: &str) -> String {
    let prefix = format!("{key}=");
    let mut out: String = conf
        .lines()
        .filter(|l| !l.trim_start().starts_with(&prefix))
        .map(|l| format!("{l}\n"))
        .collect();
    out.push_str(&format!("{prefix}{value}\n"));
    out
}

/// Shows `message` under the name field.
pub fn error(message: &str) -> String {
    json!({"version": VERSION, "updateDataModel": {"surfaceId": SURFACE, "path": "/error",
        "value": message}})
    .to_string()
}

/// Speakers of the voice model offered in `gaia voice`: the four checked in a speech to text
/// round trip (see Thoth's default `SPEAKER`).
pub const VOICES: [i32; 4] = [0, 10, 50, 100];

fn picked_text(speaker: i32) -> String {
    match VOICES.iter().position(|&v| v == speaker) {
        Some(i) => format!("Voice {} is picked.", i + 1),
        None => format!("Speaker {speaker} is picked."),
    }
}

/// The "Pick a voice" card: one button per voice to hear it, and Save.
pub fn voice_card(speaker: i32) -> Vec<String> {
    let mut components = vec![
        json!({"id": "root", "component": "Card", "child": "col"}),
        json!({"id": "col", "component": "Column", "children": ["title", "hint", "voices", "picked", "save"]}),
        json!({"id": "title", "component": "Text", "text": "Pick a voice", "variant": "h2"}),
        json!({"id": "hint", "component": "Text", "text": "Tap a voice to hear it.", "variant": "caption"}),
        json!({"id": "voices", "component": "Row",
               "children": (0..VOICES.len()).map(|i| format!("voice{i}")).collect::<Vec<_>>()}),
        json!({"id": "picked", "component": "Text", "text": {"path": "/picked"}}),
        json!({"id": "save_label", "component": "Text", "text": "Save"}),
        json!({"id": "save", "component": "Button", "child": "save_label", "variant": "primary",
               "action": {"event": {"name": "save", "context": {"speaker": {"path": "/speaker"}}}}}),
    ];
    for (i, v) in VOICES.iter().enumerate() {
        components.push(json!({"id": format!("voice{i}_label"), "component": "Text",
                               "text": format!("Voice {}", i + 1)}));
        components.push(json!({"id": format!("voice{i}"), "component": "Button",
                               "child": format!("voice{i}_label"),
                               "action": {"event": {"name": "try", "context": {"speaker": v}}}}));
    }
    lines(
        Value::Array(components),
        json!({"speaker": speaker, "picked": picked_text(speaker)}),
    )
}

/// What the owner tapped on the voice card.
#[derive(Debug, PartialEq, Eq)]
pub enum Pick {
    Try(i32),
    Save(i32),
}

/// The tap in an action line from Ra; `None` for any other line.
pub fn picked(line: &str) -> Option<Pick> {
    let v: Value = serde_json::from_str(line).ok()?;
    let a = v.get("action")?;
    let speaker = i32::try_from(a["context"]["speaker"].as_i64()?).ok()?;
    match a["name"].as_str()? {
        "try" => Some(Pick::Try(speaker)),
        "save" => Some(Pick::Save(speaker)),
        _ => None,
    }
}

/// Marks `speaker` as the picked voice on the card.
pub fn chosen(speaker: i32) -> String {
    json!({"version": VERSION, "updateDataModel": {"surfaceId": SURFACE,
        "value": {"speaker": speaker, "picked": picked_text(speaker)}}})
    .to_string()
}

/// Written when `gaia setup` finishes, so first-run setup does not start again
/// (`pantheon-gaia.service` checks for it).
pub fn setup_done(home: &str) -> String {
    format!("{home}/.config/pantheon/setup-done")
}

/// The "How long should answers be?" card: a tap on Short or Detailed saves it.
pub fn replies_card() -> Vec<String> {
    let choice = |id: &str, label: &str| {
        [
            json!({"id": format!("{id}_label"), "component": "Text", "text": label}),
            json!({"id": id, "component": "Button", "child": format!("{id}_label"),
                   "action": {"event": {"name": "replies", "context": {"replies": id}}}}),
        ]
    };
    let mut components = vec![
        json!({"id": "root", "component": "Card", "child": "col"}),
        json!({"id": "col", "component": "Column", "children": ["title", "hint", "choices"]}),
        json!({"id": "title", "component": "Text", "text": "How long should answers be?", "variant": "h2"}),
        json!({"id": "hint", "component": "Text", "text": "Short answers are spoken sooner.", "variant": "caption"}),
        json!({"id": "choices", "component": "Row", "children": ["short", "detailed"]}),
    ];
    components.extend(choice("short", "Short"));
    components.extend(choice("detailed", "Detailed"));
    lines(Value::Array(components), json!({}))
}

/// `short` or `detailed` from a tap on the replies card; `None` for any other line.
pub fn replies(line: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line).ok()?;
    let a = v.get("action")?;
    (a["name"] == "replies").then(|| a["context"]["replies"].as_str().map(String::from))?
}
