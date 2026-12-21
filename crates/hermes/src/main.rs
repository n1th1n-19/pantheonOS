//! `hermes`: serve the API gateway, or make a new token.

use hermes::{Config, app, parse_tokens};
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage:
  hermes serve [--listen ADDR] [--upstream URL] [--tokens FILE] [--ctx N]
  hermes new-token";

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("hermes: {msg}\n{USAGE}");
    ExitCode::from(2)
}

fn new_token() -> std::io::Result<String> {
    let mut bytes = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// The tokens file: systemd's credential when run as the service, else /etc/pantheon/hermes-tokens.
fn default_tokens() -> PathBuf {
    std::env::var_os("CREDENTIALS_DIRECTORY").map_or_else(
        || PathBuf::from("/etc/pantheon/hermes-tokens"),
        |d| PathBuf::from(d).join("tokens"),
    )
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("new-token") => match new_token() {
            Ok(t) => {
                println!("{t}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("hermes: cannot read /dev/urandom: {e}");
                ExitCode::from(1)
            }
        },
        Some("serve") => {
            let mut listen = "127.0.0.1:8081".to_string();
            let mut upstream = "http://127.0.0.1:8080".to_string();
            let mut tokens = default_tokens();
            let mut ctx = 4096;
            let mut rest = args[1..].iter();
            while let Some(flag) = rest.next() {
                let Some(value) = rest.next() else {
                    return usage_error(&format!("{flag} needs a value"));
                };
                match flag.as_str() {
                    "--listen" => listen = value.clone(),
                    "--upstream" => upstream = value.clone(),
                    "--tokens" => tokens = PathBuf::from(value),
                    "--ctx" => match value.parse() {
                        Ok(n) => ctx = n,
                        Err(_) => return usage_error("--ctx needs a number"),
                    },
                    _ => return usage_error(&format!("bad option {flag}")),
                }
            }
            let tokens = match std::fs::read_to_string(&tokens) {
                Ok(text) => parse_tokens(&text),
                Err(e) => {
                    eprintln!(
                        "hermes: cannot read {}: {e}; every request will get 401",
                        tokens.display()
                    );
                    Vec::new()
                }
            };
            if tokens.is_empty() {
                eprintln!("hermes: no tokens; add one made by `hermes new-token`");
            }
            let listener = match tokio::net::TcpListener::bind(&listen).await {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("hermes: cannot listen on {listen}: {e}");
                    return ExitCode::from(1);
                }
            };
            eprintln!("hermes: listening on {listen}, Athena at {upstream}");
            let config = Config {
                tokens,
                upstream,
                meminfo: PathBuf::from("/proc/meminfo"),
                ctx,
            };
            match axum::serve(listener, app(config)).await {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("hermes: {e}");
                    ExitCode::from(1)
                }
            }
        }
        _ => usage_error("unknown command"),
    }
}
