use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use ra::{Hub, Socket};

fn path(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("ra-sock-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.join("ra.sock")
}

/// Lets the socket take what the clients wrote.
fn settle(s: &mut Socket, hub: &mut Hub) -> bool {
    let mut changed = false;
    for _ in 0..20 {
        changed |= s.service(hub);
        std::thread::sleep(Duration::from_millis(5));
    }
    changed
}

const CREATE: &str = r#"{"version":"v0.9.1","createSurface":{"surfaceId":"a","catalogId":"c"}}"#;
const BUTTON: &str = r#"{"version":"v0.9.1","updateComponents":{"surfaceId":"a","components":[{"id":"root","component":"Button","child":"l","action":{"event":{"name":"go"}}},{"id":"l","component":"Text","text":"Go"}]}}"#;

#[test]
fn only_the_owner_can_reach_the_socket() {
    let p = path("mode");
    let _s = Socket::bind(&p, None).unwrap();
    let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn a_group_can_be_let_in() {
    let p = path("group");
    // a group this test may give the file to: its own
    let gid = std::fs::metadata(p.parent().unwrap()).unwrap().gid();
    let _s = Socket::bind(&p, Some(gid)).unwrap();
    let meta = std::fs::metadata(&p).unwrap();
    assert_eq!(meta.permissions().mode() & 0o777, 0o660);
    assert_eq!(meta.gid(), gid);
}

#[test]
fn a_program_shows_a_surface_and_gets_its_actions() {
    let p = path("show");
    let mut s = Socket::bind(&p, None).unwrap();
    let mut hub = Hub::default();
    let mut c = UnixStream::connect(&p).unwrap();
    writeln!(c, "{CREATE}\n{BUTTON}").unwrap();
    assert!(settle(&mut s, &mut hub));
    assert_eq!(hub.shown(), Some("a"));
    let owner = hub.owner("a").unwrap();
    s.send(&mut hub, owner, r#"{"action":"go"}"#);
    c.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut line = String::new();
    BufReader::new(&c).read_line(&mut line).unwrap();
    assert_eq!(line, "{\"action\":\"go\"}\n");
}

#[test]
fn a_bad_line_gets_an_error_back() {
    let p = path("bad");
    let mut s = Socket::bind(&p, None).unwrap();
    let mut hub = Hub::default();
    let mut c = UnixStream::connect(&p).unwrap();
    writeln!(c, "not json").unwrap();
    settle(&mut s, &mut hub);
    c.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut line = String::new();
    BufReader::new(&c).read_line(&mut line).unwrap();
    assert!(line.starts_with("{\"error\":"), "{line}");
}

#[test]
fn a_program_that_hangs_up_takes_its_surfaces_away() {
    let p = path("gone");
    let mut s = Socket::bind(&p, None).unwrap();
    let mut hub = Hub::default();
    let mut c = UnixStream::connect(&p).unwrap();
    writeln!(c, "{CREATE}").unwrap();
    settle(&mut s, &mut hub);
    assert_eq!(hub.shown(), Some("a"));
    drop(c);
    assert!(settle(&mut s, &mut hub));
    assert_eq!(hub.shown(), None);
}

#[test]
fn a_stale_socket_file_is_replaced() {
    let p = path("stale");
    drop(Socket::bind(&p, None).unwrap());
    assert!(Socket::bind(&p, None).is_ok());
}
