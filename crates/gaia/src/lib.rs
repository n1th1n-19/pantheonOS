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
    [
        json!({"version": VERSION, "createSurface": {"surfaceId": SURFACE,
            "catalogId": "https://a2ui.org/specification/v0_9_1/catalogs/basic/catalog.json"}}),
        json!({"version": VERSION, "updateComponents": {"surfaceId": SURFACE, "components": components}}),
        json!({"version": VERSION, "updateDataModel": {"surfaceId": SURFACE,
            "value": {"name": name, "error": ""}}}),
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

/// `conf` (Thoth's `KEY=VALUE` lines) with `NAME` set to `name`.
pub fn set_name(conf: &str, name: &str) -> String {
    let mut out: String = conf
        .lines()
        .filter(|l| !l.trim_start().starts_with("NAME="))
        .map(|l| format!("{l}\n"))
        .collect();
    out.push_str(&format!("NAME={name}\n"));
    out
}

/// Shows `message` under the name field.
pub fn error(message: &str) -> String {
    json!({"version": VERSION, "updateDataModel": {"surfaceId": SURFACE, "path": "/error",
        "value": message}})
    .to_string()
}
