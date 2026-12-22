use std::os::unix::net::UnixDatagram;

#[test]
fn tells_systemd_it_is_ready() {
    let path = std::env::temp_dir().join(format!("ra-notify-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let systemd = UnixDatagram::bind(&path).unwrap();
    ra::notify_ready(Some(path.as_os_str())).unwrap();
    let mut buf = [0u8; 64];
    let n = systemd.recv(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"READY=1");
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn reaches_systemds_abstract_socket() {
    use std::os::linux::net::SocketAddrExt;
    let name = format!("ra-notify-abstract-{}", std::process::id());
    let addr = std::os::unix::net::SocketAddr::from_abstract_name(&name).unwrap();
    let systemd = UnixDatagram::bind_addr(&addr).unwrap();
    ra::notify_ready(Some(format!("@{name}").as_ref())).unwrap();
    let mut buf = [0u8; 64];
    let n = systemd.recv(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"READY=1");
}

#[test]
fn without_systemd_there_is_nothing_to_tell() {
    assert!(ra::notify_ready(None).is_ok());
}
