use apis::Apis;
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// A fake root with the /proc and /sys files Apis reads, values from the Galaxy F13.
fn phone(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("apis-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    write(&root, "proc/sys/kernel/osrelease", "4.19.198-pantheon\n");
    write(&root, "proc/sys/kernel/hostname", "f13\n");
    write(&root, "proc/uptime", "1234.56 9000.00\n");
    write(
        &root,
        "proc/cpuinfo",
        "processor\t: 0\nBogoMIPS\t: 52.00\n\nprocessor\t: 1\nBogoMIPS\t: 52.00\n",
    );
    write(
        &root,
        "proc/meminfo",
        "MemTotal:        3790000 kB\nMemFree:          300000 kB\nMemAvailable:    2000000 kB\nSwapTotal:       1895000 kB\nSwapFree:        1800000 kB\n",
    );
    for (dir, kind) in [("ac", "Mains"), ("battery", "Battery"), ("usb", "USB")] {
        write(
            &root,
            &format!("sys/class/power_supply/{dir}/type"),
            &format!("{kind}\n"),
        );
    }
    let b = "sys/class/power_supply/battery";
    write(&root, &format!("{b}/capacity"), "87\n");
    write(&root, &format!("{b}/status"), "Not charging\n");
    write(&root, &format!("{b}/health"), "Good\n");
    write(&root, &format!("{b}/temp"), "296\n");
    write(&root, &format!("{b}/voltage_now"), "4370000\n");
    for (z, kind, t) in [
        ("thermal_zone0", "LITTLE0", "45000"),
        ("thermal_zone4", "battery", "29600"),
    ] {
        write(
            &root,
            &format!("sys/class/thermal/{z}/type"),
            &format!("{kind}\n"),
        );
        write(
            &root,
            &format!("sys/class/thermal/{z}/temp"),
            &format!("{t}\n"),
        );
    }
    root
}

fn apis(root: &Path) -> Apis {
    Apis {
        root: root.to_path_buf(),
        models: root.join("models"),
        athena: "http://127.0.0.1:9".into(),
    }
}

fn rpc(a: &Apis, req: Value) -> Value {
    serde_json::from_str(&a.handle_line(&req.to_string())).unwrap()
}

fn result(a: &Apis, method: &str) -> Value {
    let r = rpc(a, json!({"jsonrpc": "2.0", "id": 1, "method": method}));
    assert_eq!(r["jsonrpc"], "2.0");
    assert_eq!(r["id"], 1);
    assert!(r.get("error").is_none(), "{method}: {r}");
    r["result"].clone()
}

#[test]
fn every_method_in_the_spec_is_served_and_nothing_else() {
    let spec: Value = serde_json::from_str(apis::SPEC).unwrap();
    let mut in_spec: Vec<&str> = spec["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    in_spec.sort();
    let mut served = apis::METHODS.to_vec();
    served.sort();
    assert_eq!(in_spec, served);
}

#[test]
fn discover_returns_the_spec() {
    let root = phone("discover");
    let r = result(&apis(&root), "rpc.discover");
    assert_eq!(r["openrpc"], "1.3.2");
    assert_eq!(r["info"]["title"], "Apis: the PantheonOS system API");
}

#[test]
fn system_info_reads_proc() {
    let root = phone("info");
    let r = result(&apis(&root), "system.info");
    assert_eq!(
        r,
        json!({"kernel": "4.19.198-pantheon", "hostname": "f13", "cpus": 2, "uptime_s": 1234.56})
    );
}

#[test]
fn memory_stats_are_bytes() {
    let root = phone("mem");
    let r = result(&apis(&root), "memory.stats");
    assert_eq!(
        r,
        json!({
            "total": 3790000u64 * 1024,
            "available": 2000000u64 * 1024,
            "swap_total": 1895000u64 * 1024,
            "swap_free": 1800000u64 * 1024,
        })
    );
}

#[test]
fn battery_is_the_supply_of_type_battery() {
    let root = phone("battery");
    let r = result(&apis(&root), "power.battery");
    assert_eq!(
        r,
        json!({"capacity": 87, "status": "Not charging", "health": "Good", "temp_c": 29.6, "voltage_v": 4.37})
    );
}

#[test]
fn no_battery_is_a_server_error() {
    let root = phone("nobattery");
    fs::remove_dir_all(root.join("sys/class/power_supply/battery")).unwrap();
    let r = rpc(
        &apis(&root),
        json!({"jsonrpc": "2.0", "id": 7, "method": "power.battery"}),
    );
    assert_eq!(r["id"], 7);
    assert_eq!(r["error"]["code"], -32000);
}

#[test]
fn thermal_lists_every_zone_in_degrees() {
    let root = phone("thermal");
    let r = result(&apis(&root), "power.thermal");
    assert_eq!(
        r,
        json!([
            {"zone": "thermal_zone0", "type": "LITTLE0", "temp_c": 45.0},
            {"zone": "thermal_zone4", "type": "battery", "temp_c": 29.6},
        ])
    );
}

#[test]
fn models_list_marks_downloaded_and_fitting_models() {
    let root = phone("models");
    let small = mimir::Catalog::builtin()
        .get("qwen3.5-0.8b")
        .unwrap()
        .clone();
    write(
        &root,
        &format!("models/{}/{}", small.id, small.file),
        "gguf",
    );
    let r = result(&apis(&root), "models.list");
    let list = r.as_array().unwrap();
    assert_eq!(list.len(), mimir::Catalog::builtin().models.len());
    let q = list.iter().find(|m| m["id"] == small.id).unwrap();
    assert_eq!(q["downloaded"], true);
    assert_eq!(q["fits"], true, "{q}");
    assert_eq!(q["job"], "chat");
    assert!(
        list.iter()
            .filter(|m| m["id"] != small.id)
            .all(|m| m["downloaded"] == false)
    );
    // 2 GB available: a model needing more is reported as not fitting
    assert!(
        list.iter()
            .any(|m| m["fits"] == false && m["need"].as_u64().unwrap() > 2048000 * 1024)
    );
}

#[test]
fn chat_forwards_the_body_to_athena() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let seen = std::thread::spawn(move || {
        let (mut s, _) = server.accept().unwrap();
        let mut buf = vec![0; 65536];
        let mut got = String::new();
        while !got.contains("\"messages\"") {
            let n = s.read(&mut buf).unwrap();
            got.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
        let body = r#"{"choices":[{"message":{"role":"assistant","content":"hi"}}]}"#;
        write!(
            s,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        got
    });
    let root = phone("chat");
    let mut a = apis(&root);
    a.athena = format!("http://127.0.0.1:{port}");
    let params =
        json!({"model": "qwen3.5-0.8b", "messages": [{"role": "user", "content": "hello"}]});
    let r = rpc(
        &a,
        json!({"jsonrpc": "2.0", "id": 2, "method": "ai.chat", "params": params}),
    );
    assert_eq!(r["result"]["choices"][0]["message"]["content"], "hi", "{r}");
    let request = seen.join().unwrap();
    assert!(
        request.starts_with("POST /v1/chat/completions "),
        "{request}"
    );
    assert!(request.contains("\"content\":\"hello\""), "{request}");
}

#[test]
fn chat_needs_model_and_messages_and_no_streaming() {
    let root = phone("chatparams");
    let a = apis(&root);
    for params in [
        json!({"messages": []}),
        json!({"model": "m"}),
        json!({"model": "m", "messages": [], "stream": true}),
    ] {
        let r = rpc(
            &a,
            json!({"jsonrpc": "2.0", "id": 3, "method": "ai.chat", "params": params}),
        );
        assert_eq!(r["error"]["code"], -32602, "{params}: {r}");
    }
}

#[test]
fn json_rpc_errors() {
    let root = phone("errors");
    let a = apis(&root);
    let parse: Value = serde_json::from_str(&a.handle_line("{not json")).unwrap();
    assert_eq!(parse["error"]["code"], -32700);
    assert_eq!(parse["id"], Value::Null);
    let invalid = rpc(&a, json!({"id": 4, "method": "system.info"}));
    assert_eq!(invalid["error"]["code"], -32600);
    let unknown = rpc(
        &a,
        json!({"jsonrpc": "2.0", "id": 5, "method": "power.reboot"}),
    );
    assert_eq!(unknown["error"]["code"], -32601);
    assert_eq!(unknown["id"], 5);
}
