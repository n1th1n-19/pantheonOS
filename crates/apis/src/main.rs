use apis::Apis;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

const USAGE: &str = "usage: apis serve [--socket FILE] [--models DIR] [--athena URL]
       apis call METHOD [PARAMS_JSON] [--socket FILE]";
const SOCKET: &str = "/run/apis/apis.sock";

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("apis: {msg}\n{USAGE}");
    ExitCode::from(2)
}

/// The connecting process, from the kernel (SO_PEERCRED), not from anything it sent.
fn peer(s: &UnixStream) -> (u32, i32) {
    let mut cred = libc::ucred {
        pid: 0,
        uid: u32::MAX,
        gid: 0,
    };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: cred and len are valid for the call and len holds cred's size.
    let rc = unsafe {
        libc::getsockopt(
            s.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut cred).cast(),
            &mut len,
        )
    };
    if rc == 0 {
        (cred.uid, cred.pid)
    } else {
        (u32::MAX, 0)
    }
}

fn connection(apis: &Apis, s: UnixStream) {
    let (uid, pid) = peer(&s);
    let Ok(mut out) = s.try_clone() else { return };
    for line in BufReader::new(s).lines() {
        let Ok(line) = line else { return };
        if line.trim().is_empty() {
            continue;
        }
        // log who called what, never the params: a chat holds the user's words
        let method = serde_json::from_str::<Value>(&line)
            .ok()
            .and_then(|v| v.get("method")?.as_str().map(String::from))
            .unwrap_or_default();
        eprintln!("apis: uid={uid} pid={pid} method={method}");
        let reply = apis.handle_line(&line);
        if writeln!(out, "{reply}").is_err() {
            return;
        }
    }
}

fn serve(args: &[String]) -> ExitCode {
    let mut socket = PathBuf::from(SOCKET);
    let mut apis = Apis {
        root: "/".into(),
        models: "/userdata/pantheon/models".into(),
        athena: "http://127.0.0.1:8080".into(),
    };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let Some(v) = it.next() else {
            return usage_error(&format!("{flag} needs a value"));
        };
        match flag.as_str() {
            "--socket" => socket = v.into(),
            "--models" => apis.models = v.into(),
            "--athena" => apis.athena = v.clone(),
            "--root" => apis.root = v.into(),
            _ => return usage_error(&format!("unknown option {flag}")),
        }
    }
    // a socket left by a previous run would make bind fail
    let _ = std::fs::remove_file(&socket);
    let listener = match UnixListener::bind(&socket) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("apis: {}: {e}", socket.display());
            return ExitCode::FAILURE;
        }
    };
    // any local user may connect; each method decides what its caller may do
    if let Err(e) = std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o666)) {
        eprintln!("apis: {}: {e}", socket.display());
        return ExitCode::FAILURE;
    }
    eprintln!("apis: listening on {}", socket.display());
    let apis = Arc::new(apis);
    for s in listener.incoming().flatten() {
        let apis = Arc::clone(&apis);
        std::thread::spawn(move || connection(&apis, s));
    }
    ExitCode::SUCCESS
}

fn call(args: &[String]) -> ExitCode {
    let mut socket = PathBuf::from(SOCKET);
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--socket" {
            match it.next() {
                Some(v) => socket = v.into(),
                None => return usage_error("--socket needs a value"),
            }
        } else {
            rest.push(a);
        }
    }
    let (method, params) = match rest.as_slice() {
        [m] => (m.as_str(), Value::Null),
        [m, p] => match serde_json::from_str(p) {
            Ok(v) => (m.as_str(), v),
            Err(e) => return usage_error(&format!("params are not JSON: {e}")),
        },
        _ => return usage_error("call needs a method"),
    };
    let mut req = json!({"jsonrpc": "2.0", "id": 1, "method": method});
    if !params.is_null() {
        req["params"] = params;
    }
    let reply = UnixStream::connect(&socket).and_then(|mut s| {
        writeln!(s, "{req}")?;
        let mut line = String::new();
        BufReader::new(s).read_line(&mut line)?;
        Ok(line)
    });
    let reply: Value = match reply.map(|l| serde_json::from_str(&l)) {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            eprintln!("apis: bad reply: {e}");
            return ExitCode::FAILURE;
        }
        Err(e) => {
            eprintln!("apis: {}: {e}", socket.display());
            return ExitCode::FAILURE;
        }
    };
    if let Some(e) = reply.get("error") {
        eprintln!(
            "apis: error {}: {}",
            e["code"],
            e["message"].as_str().unwrap_or("")
        );
        return ExitCode::FAILURE;
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&reply["result"]).unwrap()
    );
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("serve") => serve(&args[1..]),
        Some("call") => call(&args[1..]),
        _ => usage_error("unknown command"),
    }
}
