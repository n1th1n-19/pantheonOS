//! Apis: the PantheonOS system API. JSON-RPC 2.0, one request per line; `apis/spec/openrpc.json`
//! is the contract and `rpc.discover` serves it.
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};

pub const SPEC: &str = include_str!("../../../apis/spec/openrpc.json");
pub const METHODS: &[&str] = &[
    "rpc.discover",
    "system.info",
    "memory.stats",
    "power.battery",
    "power.thermal",
    "models.list",
    "ai.chat",
];

pub struct Apis {
    /// "/" on the phone; tests point it at a fake tree with proc/ and sys/.
    pub root: PathBuf,
    /// Mimir's model folder.
    pub models: PathBuf,
    /// Athena's address, without a path.
    pub athena: String,
}

#[derive(Debug)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

fn err(code: i64, message: impl Into<String>) -> RpcError {
    RpcError {
        code,
        message: message.into(),
    }
}

/// A server error (-32000), for a fact the phone could not give.
fn server(message: impl Into<String>) -> RpcError {
    err(-32000, message)
}

impl Apis {
    /// One request line in, one response line out (no newline).
    pub fn handle_line(&self, line: &str) -> String {
        let (id, outcome) = match serde_json::from_str::<Value>(line) {
            Err(e) => (Value::Null, Err(err(-32700, format!("parse error: {e}")))),
            Ok(req) => {
                let id = req.get("id").cloned().unwrap_or(Value::Null);
                (id, self.request(&req))
            }
        };
        let body = match outcome {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err(e) => {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": e.code, "message": e.message}})
            }
        };
        body.to_string()
    }

    fn request(&self, req: &Value) -> Result<Value, RpcError> {
        let method = req.get("method").and_then(Value::as_str);
        let (Some("2.0"), Some(method)) = (req.get("jsonrpc").and_then(Value::as_str), method)
        else {
            return Err(err(
                -32600,
                "invalid request: needs jsonrpc \"2.0\" and a method",
            ));
        };
        let params = req.get("params").cloned().unwrap_or(Value::Null);
        self.call(method, &params)
    }

    pub fn call(&self, method: &str, params: &Value) -> Result<Value, RpcError> {
        match method {
            "rpc.discover" => Ok(serde_json::from_str(SPEC).expect("the spec is valid JSON")),
            "system.info" => self.system_info(),
            "memory.stats" => self.memory_stats(),
            "power.battery" => self.battery(),
            "power.thermal" => self.thermal(),
            "models.list" => self.models_list(),
            "ai.chat" => self.chat(params),
            _ => Err(err(-32601, format!("method not found: {method}"))),
        }
    }

    fn read(&self, rel: impl AsRef<Path>) -> Result<String, RpcError> {
        let p = self.root.join(rel);
        fs::read_to_string(&p)
            .map(|s| s.trim().to_string())
            .map_err(|e| server(format!("{}: {e}", p.display())))
    }

    fn system_info(&self) -> Result<Value, RpcError> {
        let uptime: f64 = self
            .read("proc/uptime")?
            .split_whitespace()
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| server("proc/uptime: no number"))?;
        let cpus = self
            .read("proc/cpuinfo")?
            .lines()
            .filter(|l| l.starts_with("processor"))
            .count();
        Ok(json!({
            "kernel": self.read("proc/sys/kernel/osrelease")?,
            "hostname": self.read("proc/sys/kernel/hostname")?,
            "cpus": cpus,
            "uptime_s": uptime,
        }))
    }

    fn memory_stats(&self) -> Result<Value, RpcError> {
        let meminfo = self.read("proc/meminfo")?;
        let kb = |key: &str| -> Result<u64, RpcError> {
            meminfo
                .lines()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
                .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
                .map(|v| v * 1024)
                .ok_or_else(|| server(format!("proc/meminfo: no {key}")))
        };
        Ok(json!({
            "total": kb("MemTotal")?,
            "available": kb("MemAvailable")?,
            "swap_total": kb("SwapTotal")?,
            "swap_free": kb("SwapFree")?,
        }))
    }

    /// Folders under `rel`, sorted by name.
    fn entries(&self, rel: &str) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = fs::read_dir(self.root.join(rel))
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    fn battery(&self) -> Result<Value, RpcError> {
        let dir = self
            .entries("sys/class/power_supply")
            .into_iter()
            .find(|d| self.read(d.join("type")).is_ok_and(|t| t == "Battery"))
            .ok_or_else(|| server("no battery: no power supply of type Battery"))?;
        let num = |f: &str| self.read(dir.join(f)).ok()?.parse::<f64>().ok();
        let mut b = Map::new();
        b.insert("capacity".into(), json!(num("capacity").map(|c| c as i64)));
        b.insert("status".into(), json!(self.read(dir.join("status")).ok()));
        // optional fields appear only when the phone reports them
        if let Ok(h) = self.read(dir.join("health")) {
            b.insert("health".into(), json!(h));
        }
        if let Some(t) = num("temp") {
            b.insert("temp_c".into(), json!(t / 10.0)); // tenths of a degree
        }
        if let Some(v) = num("voltage_now") {
            b.insert("voltage_v".into(), json!(v / 1e6)); // microvolts
        }
        Ok(Value::Object(b))
    }

    fn thermal(&self) -> Result<Value, RpcError> {
        let zones = self
            .entries("sys/class/thermal")
            .into_iter()
            .filter(|d| {
                d.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("thermal_zone"))
            })
            .filter_map(|d| {
                let temp: f64 = self.read(d.join("temp")).ok()?.parse().ok()?;
                Some(json!({
                    "zone": d.file_name()?.to_string_lossy(),
                    "type": self.read(d.join("type")).ok()?,
                    "temp_c": temp / 1000.0, // millidegrees
                }))
            })
            .collect();
        Ok(Value::Array(zones))
    }

    fn models_list(&self) -> Result<Value, RpcError> {
        let available = mimir::mem_available(&self.read("proc/meminfo")?)
            .ok_or_else(|| server("proc/meminfo: no MemAvailable"))?;
        let list = mimir::Catalog::builtin()
            .models
            .iter()
            .map(|m| {
                let fit = mimir::check_fit(m, m.default_ctx, mimir::Cache::Q8_0, available);
                json!({
                    "id": m.id,
                    "name": m.name,
                    "job": format!("{:?}", m.job).to_lowercase(),
                    "bytes": m.bytes,
                    "license": m.license,
                    "downloaded": self.models.join(&m.id).join(&m.file).exists(),
                    "fits": fit.fits,
                    "need": fit.need,
                })
            })
            .collect();
        Ok(Value::Array(list))
    }

    fn chat(&self, params: &Value) -> Result<Value, RpcError> {
        let p = params
            .as_object()
            .ok_or_else(|| err(-32602, "params must be an object"))?;
        if !p.get("model").is_some_and(Value::is_string) {
            return Err(err(-32602, "model must be a string"));
        }
        if !p.get("messages").is_some_and(Value::is_array) {
            return Err(err(-32602, "messages must be an array"));
        }
        if p.get("stream").and_then(Value::as_bool) == Some(true) {
            return Err(err(-32602, "stream is not supported"));
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .into();
        let mut r = agent
            .post(format!("{}/v1/chat/completions", self.athena))
            .header("Content-Type", "application/json")
            .send(params.to_string())
            .map_err(|e| server(format!("athena: {e}")))?;
        let status = r.status();
        let body = r
            .body_mut()
            .read_to_string()
            .map_err(|e| server(format!("athena: {e}")))?;
        if !status.is_success() {
            return Err(server(format!("athena {status}: {body}")));
        }
        serde_json::from_str(&body).map_err(|e| server(format!("athena: {e}")))
    }
}
