//! A2UI v0.9 surfaces for small screens.
//!
//! [`Surfaces::apply`] takes the message stream one JSON line at a time (`createSurface`,
//! `updateComponents`, `updateDataModel`, `deleteSurface`). [`Surface::view`] flattens a surface
//! into what a phone draws: a column of blocks, each a card or plain, each a list of rows of
//! widgets. Deeper nesting folds into that shape, so a renderer without recursion (Slint) can
//! draw any surface.
//!
//! The stream comes from a language model, so it is untrusted: unknown components are skipped,
//! cycles and deep or wide trees are cut off, and no input panics.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

/// Components one surface may hold.
pub const MAX_COMPONENTS: usize = 500;
/// Nesting depth followed when building a view.
pub const MAX_DEPTH: usize = 16;
/// Components visited when building one view, so shared children cannot multiply without end.
pub const MAX_VISITS: usize = 2000;
/// Items one template repeats for.
pub const MAX_ITEMS: usize = 200;
/// Longest message accepted, in bytes.
pub const MAX_MESSAGE: usize = 256 * 1024;

const VERSION: &str = "v0.9.1";

#[derive(Debug, Default)]
pub struct Surfaces {
    surfaces: HashMap<String, Surface>,
}

#[derive(Debug)]
pub struct Surface {
    id: String,
    pub catalog_id: String,
    components: HashMap<String, Value>,
    data: Value,
}

/// A flattened surface.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct View {
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub card: bool,
    pub rows: Vec<Vec<Leaf>>,
}

/// One widget. `scope` is the data path of the template item it was made for (empty outside
/// templates); pass it back to [`Surface::action`] and [`Surface::input`].
#[derive(Debug, Clone, PartialEq)]
pub enum Leaf {
    Text {
        id: String,
        text: String,
        variant: String,
    },
    Button {
        id: String,
        scope: String,
        label: String,
        primary: bool,
    },
    CheckBox {
        id: String,
        scope: String,
        label: String,
        checked: bool,
    },
    TextField {
        id: String,
        scope: String,
        label: String,
        value: String,
    },
    Slider {
        id: String,
        scope: String,
        value: f64,
        min: f64,
        max: f64,
    },
    Divider,
}

impl Surfaces {
    /// Applies one message. On error nothing changes.
    pub fn apply(&mut self, line: &str) -> Result<(), String> {
        if line.len() > MAX_MESSAGE {
            return Err(format!("message longer than {MAX_MESSAGE} bytes"));
        }
        let msg: Value = serde_json::from_str(line).map_err(|e| format!("not JSON: {e}"))?;
        let version = msg.get("version").and_then(Value::as_str).unwrap_or("");
        if !version.starts_with("v0.9") {
            return Err(format!("unsupported version {version:?}"));
        }
        let kinds = [
            "createSurface",
            "updateComponents",
            "updateDataModel",
            "deleteSurface",
        ];
        let mut found = kinds.iter().filter_map(|k| msg.get(*k).map(|b| (*k, b)));
        let (kind, body) = match (found.next(), found.next()) {
            (Some(one), None) => one,
            _ => return Err("a message needs exactly one of createSurface, updateComponents, updateDataModel, deleteSurface".into()),
        };
        let id = body
            .get("surfaceId")
            .and_then(Value::as_str)
            .ok_or("surfaceId missing")?;
        match kind {
            "createSurface" => {
                if self.surfaces.contains_key(id) {
                    return Err(format!("surface {id} already exists"));
                }
                let catalog = body
                    .get("catalogId")
                    .and_then(Value::as_str)
                    .ok_or("catalogId missing")?;
                self.surfaces.insert(
                    id.into(),
                    Surface {
                        id: id.into(),
                        catalog_id: catalog.into(),
                        components: HashMap::new(),
                        data: json!({}),
                    },
                );
            }
            "deleteSurface" => {
                self.surfaces.remove(id).ok_or(format!("no surface {id}"))?;
            }
            _ => {
                let s = self
                    .surfaces
                    .get_mut(id)
                    .ok_or(format!("no surface {id}"))?;
                if kind == "updateComponents" {
                    s.update_components(body)?;
                } else {
                    let path = body.get("path").and_then(Value::as_str).unwrap_or("/");
                    set(&mut s.data, path, body.get("value").cloned())?;
                }
            }
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Surface> {
        self.surfaces.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Surface> {
        self.surfaces.get_mut(id)
    }
}

impl Surface {
    fn update_components(&mut self, body: &Value) -> Result<(), String> {
        let list = body
            .get("components")
            .and_then(Value::as_array)
            .ok_or("components missing")?;
        let mut new = Vec::with_capacity(list.len());
        for c in list {
            let id = c
                .get("id")
                .and_then(Value::as_str)
                .ok_or("component without id")?;
            c.get("component")
                .and_then(Value::as_str)
                .ok_or(format!("component {id} has no type"))?;
            new.push((id.to_string(), c.clone()));
        }
        let added = new
            .iter()
            .filter(|(id, _)| !self.components.contains_key(id))
            .count();
        if self.components.len() + added > MAX_COMPONENTS {
            return Err(format!("more than {MAX_COMPONENTS} components"));
        }
        self.components.extend(new);
        Ok(())
    }

    /// The surface flattened into blocks and rows.
    pub fn view(&self) -> View {
        let mut b = Builder {
            s: self,
            blocks: Vec::new(),
            path: HashSet::new(),
            visits: 0,
        };
        b.top("root", "", 0);
        View { blocks: b.blocks }
    }

    /// The `action` message for a tap on component `id` (made for `scope`), or `None` if it has
    /// no server event. `timestamp` is ISO 8601.
    pub fn action(&self, id: &str, scope: &str, timestamp: &str) -> Option<Value> {
        let event = self.components.get(id)?.get("action")?.get("event")?;
        let name = event.get("name")?.as_str()?;
        let mut context = Map::new();
        if let Some(Value::Object(c)) = event.get("context") {
            for (k, v) in c {
                context.insert(k.clone(), self.resolve(v, scope));
            }
        }
        Some(json!({"version": VERSION, "action": {
            "name": name, "surfaceId": self.id, "sourceComponentId": id,
            "timestamp": timestamp, "context": context,
        }}))
    }

    /// The user changed an input (text field, check box, slider): writes `value` to the path its
    /// `value` property is bound to. Inputs with a literal value keep it.
    pub fn input(&mut self, id: &str, scope: &str, value: Value) {
        let Some(path) = self
            .components
            .get(id)
            .and_then(|c| c.get("value"))
            .and_then(|v| v.get("path"))
            .and_then(Value::as_str)
        else {
            return;
        };
        let _ = set(&mut self.data, &absolute(scope, path), Some(value));
    }

    /// A dynamic value: a literal, or `{"path": ...}` looked up in the data model. Function calls
    /// are not run.
    fn resolve(&self, v: &Value, scope: &str) -> Value {
        match v.get("path").and_then(Value::as_str) {
            Some(p) if v.is_object() => self
                .data
                .pointer(&pointer(&absolute(scope, p)))
                .cloned()
                .unwrap_or(Value::Null),
            _ if v.get("call").is_some() => Value::Null,
            _ => v.clone(),
        }
    }

    fn text(&self, v: Option<&Value>, scope: &str) -> String {
        match v.map(|v| self.resolve(v, scope)) {
            Some(Value::String(s)) => s,
            Some(Value::Null) | None => String::new(),
            Some(other) if other.is_object() || other.is_array() => String::new(),
            Some(other) => other.to_string(),
        }
    }
}

struct Builder<'a> {
    s: &'a Surface,
    blocks: Vec<Block>,
    /// Components on the way from the root to here, to cut cycles.
    path: HashSet<(String, String)>,
    visits: usize,
}

impl Builder<'_> {
    /// Enters component `id`, or returns `None` for a missing, cyclic, too deep or over-budget one.
    fn enter(&mut self, id: &str, scope: &str, depth: usize) -> Option<&Value> {
        self.visits += 1;
        if depth > MAX_DEPTH
            || self.visits > MAX_VISITS
            || !self.path.insert((id.into(), scope.into()))
        {
            return None;
        }
        self.s.components.get(id).or_else(|| {
            self.path.remove(&(id.into(), scope.into()));
            None
        })
    }

    fn leave(&mut self, id: &str, scope: &str) {
        self.path.remove(&(id.into(), scope.into()));
    }

    /// The surface's own column: cards become blocks, everything else rows of a plain block.
    fn top(&mut self, id: &str, scope: &str, depth: usize) {
        let Some(c) = self.enter(id, scope, depth).cloned() else {
            return;
        };
        match kind(&c) {
            "Column" | "List" => {
                for (child, s) in self.children(&c, scope) {
                    self.top(&child, &s, depth + 1);
                }
            }
            "Card" => {
                let rows = match c.get("child").and_then(Value::as_str) {
                    Some(child) => self.rows(child, scope, depth + 1),
                    None => Vec::new(),
                };
                self.blocks.push(Block { card: true, rows });
            }
            _ => {
                self.leave(id, scope);
                let row = self.row(id, scope, depth);
                if !row.is_empty() {
                    match self.blocks.last_mut() {
                        Some(b) if !b.card => b.rows.push(row),
                        _ => self.blocks.push(Block {
                            card: false,
                            rows: vec![row],
                        }),
                    }
                }
                return;
            }
        }
        self.leave(id, scope);
    }

    /// Rows inside a card: columns stack, nested cards fold in.
    fn rows(&mut self, id: &str, scope: &str, depth: usize) -> Vec<Vec<Leaf>> {
        let Some(c) = self.enter(id, scope, depth).cloned() else {
            return Vec::new();
        };
        let rows = match kind(&c) {
            "Column" | "List" => {
                let mut rows = Vec::new();
                for (child, s) in self.children(&c, scope) {
                    rows.extend(self.rows(&child, &s, depth + 1));
                }
                rows
            }
            "Card" => match c.get("child").and_then(Value::as_str) {
                Some(child) => self.rows(child, scope, depth + 1),
                None => Vec::new(),
            },
            _ => {
                self.leave(id, scope);
                let row = self.row(id, scope, depth);
                return if row.is_empty() {
                    Vec::new()
                } else {
                    vec![row]
                };
            }
        };
        self.leave(id, scope);
        rows
    }

    /// One row: rows join side by side; a column inside a row folds into it.
    fn row(&mut self, id: &str, scope: &str, depth: usize) -> Vec<Leaf> {
        let Some(c) = self.enter(id, scope, depth).cloned() else {
            return Vec::new();
        };
        let s = self.s;
        let lit = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let num = |k: &str, d: f64| match c.get(k) {
            Some(v) => s.resolve(v, scope).as_f64().unwrap_or(d),
            None => d,
        };
        let own = |id: &str| (id.to_string(), scope.to_string());
        let leaves = match kind(&c) {
            "Row" | "Column" | "List" | "Card" => {
                let kids = match c.get("child").and_then(Value::as_str) {
                    Some(child) => vec![(child.to_string(), scope.to_string())],
                    None => self.children(&c, scope),
                };
                let mut leaves = Vec::new();
                for (child, cs) in kids {
                    leaves.extend(self.row(&child, &cs, depth + 1));
                }
                leaves
            }
            "Text" => vec![Leaf::Text {
                id: id.into(),
                text: s.text(c.get("text"), scope),
                variant: lit("variant"),
            }],
            "Button" => {
                let label = match c.get("child").and_then(Value::as_str) {
                    Some(child) => self
                        .row(child, scope, depth + 1)
                        .into_iter()
                        .filter_map(|l| {
                            if let Leaf::Text { text, .. } = l {
                                Some(text)
                            } else {
                                None
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" "),
                    None => String::new(),
                };
                let (id, scope) = own(id);
                vec![Leaf::Button {
                    id,
                    scope,
                    label,
                    primary: lit("variant") == "primary",
                }]
            }
            "CheckBox" => {
                let checked =
                    c.get("value").map(|v| s.resolve(v, scope)) == Some(Value::Bool(true));
                let label = s.text(c.get("label"), scope);
                let (id, scope) = own(id);
                vec![Leaf::CheckBox {
                    id,
                    scope,
                    label,
                    checked,
                }]
            }
            "TextField" => {
                let (label, value) = (s.text(c.get("label"), scope), s.text(c.get("value"), scope));
                let (id, scope) = own(id);
                vec![Leaf::TextField {
                    id,
                    scope,
                    label,
                    value,
                }]
            }
            "Slider" => {
                let (min, max) = (num("min", 0.0), num("max", 100.0));
                let value = num("value", min);
                let (id, scope) = own(id);
                vec![Leaf::Slider {
                    id,
                    scope,
                    value,
                    min,
                    max,
                }]
            }
            "Divider" => vec![Leaf::Divider],
            _ => Vec::new(),
        };
        self.leave(id, scope);
        leaves
    }

    /// Child ids with the scope each is drawn in: a static list, one `child`, or a template that
    /// repeats `componentId` for each item of the array at `path`.
    fn children(&self, c: &Value, scope: &str) -> Vec<(String, String)> {
        match c.get("children") {
            Some(Value::Array(ids)) => ids
                .iter()
                .filter_map(Value::as_str)
                .map(|i| (i.to_string(), scope.to_string()))
                .collect(),
            Some(t @ Value::Object(_)) => {
                let (Some(path), Some(tpl)) = (
                    t.get("path").and_then(Value::as_str),
                    t.get("componentId").and_then(Value::as_str),
                ) else {
                    return Vec::new();
                };
                let base = absolute(scope, path);
                let n = self
                    .s
                    .data
                    .pointer(&pointer(&base))
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                (0..n.min(MAX_ITEMS))
                    .map(|i| {
                        (
                            tpl.to_string(),
                            format!("{}/{i}", base.trim_end_matches('/')),
                        )
                    })
                    .collect()
            }
            _ => match c.get("child").and_then(Value::as_str) {
                Some(child) => vec![(child.to_string(), scope.to_string())],
                None => Vec::new(),
            },
        }
    }
}

fn kind(c: &Value) -> &str {
    c.get("component").and_then(Value::as_str).unwrap_or("")
}

/// A path relative to a template item (`title`) or absolute (`/user/name`).
fn absolute(scope: &str, path: &str) -> String {
    if path.starts_with('/') {
        path.to_string()
    } else {
        format!("{scope}/{path}")
    }
}

/// serde_json's pointer wants "" for the whole document, A2UI writes "/".
fn pointer(path: &str) -> String {
    if path == "/" {
        String::new()
    } else {
        path.to_string()
    }
}

/// Writes `value` at JSON Pointer `path`, creating objects on the way; `None` removes the key.
fn set(data: &mut Value, path: &str, value: Option<Value>) -> Result<(), String> {
    if path.is_empty() || path == "/" {
        *data = value.unwrap_or_else(|| json!({}));
        return Ok(());
    }
    let Some(rest) = path.strip_prefix('/') else {
        return Err(format!("path {path:?} is not a JSON Pointer"));
    };
    let keys: Vec<String> = rest
        .split('/')
        .map(|k| k.replace("~1", "/").replace("~0", "~"))
        .collect();
    let (last, parents) = keys.split_last().expect("split gives at least one key");
    let mut at = data;
    for k in parents {
        if !at.is_object() && !at.is_array() {
            *at = json!({});
        }
        at = match at {
            Value::Array(a) => {
                let i: usize = k
                    .parse()
                    .map_err(|_| format!("{k:?} is not an array index"))?;
                a.get_mut(i).ok_or(format!("index {i} out of range"))?
            }
            Value::Object(o) => o.entry(k.clone()).or_insert_with(|| json!({})),
            _ => unreachable!("made an object above"),
        };
    }
    match (at, value) {
        (Value::Array(a), v) => {
            let i: usize = last
                .parse()
                .map_err(|_| format!("{last:?} is not an array index"))?;
            match v {
                Some(v) if i < a.len() => a[i] = v,
                Some(v) if i == a.len() => a.push(v),
                None if i < a.len() => {
                    a.remove(i);
                }
                _ => return Err(format!("index {i} out of range")),
            }
        }
        (at, v) => {
            if !at.is_object() {
                *at = json!({});
            }
            let o = at.as_object_mut().expect("object");
            match v {
                Some(v) => {
                    o.insert(last.clone(), v);
                }
                None => {
                    o.remove(last);
                }
            }
        }
    }
    Ok(())
}
