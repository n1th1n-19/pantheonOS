//! Ra's socket: programs write A2UI messages to it, one per line, and read back the actions of the
//! surfaces they created. A bad line is answered with `{"error": "..."}`.

use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

use crate::{Client, Hub, Lines};

pub struct Socket {
    listener: UnixListener,
    clients: Vec<(Client, UnixStream, Lines)>,
    next: Client,
}

impl Socket {
    /// Listens at `path`, readable and writable by Ra's own user only: a program that can show a
    /// surface can draw buttons the owner will trust.
    /// Only the owner may connect, plus members of `group` when one is given.
    pub fn bind(path: &Path, group: Option<u32>) -> std::io::Result<Self> {
        // a socket file left by an earlier Ra refuses the bind; nothing can be listening on it
        // while this Ra holds the screen
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let listener = UnixListener::bind(path)?;
        let mode = match group {
            Some(gid) => {
                std::os::unix::fs::chown(path, None, Some(gid))?;
                0o660
            }
            None => 0o600,
        };
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            clients: Vec::new(),
            next: 1,
        })
    }

    /// File descriptors to wait on.
    pub fn fds(&self) -> Vec<RawFd> {
        let mut fds = vec![self.listener.as_raw_fd()];
        fds.extend(self.clients.iter().map(|c| c.1.as_raw_fd()));
        fds
    }

    /// Takes new connections and every line waiting; true when a surface changed.
    pub fn service(&mut self, hub: &mut Hub) -> bool {
        while let Ok((stream, _)) = self.listener.accept() {
            if stream.set_nonblocking(true).is_ok() {
                self.clients.push((self.next, stream, Lines::default()));
                self.next += 1;
            }
        }
        let (mut changed, mut gone) = (false, Vec::new());
        let mut buf = [0u8; 16 * 1024];
        for (id, stream, lines) in &mut self.clients {
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => {
                        gone.push(*id);
                        break;
                    }
                    Ok(n) => match lines.push(&buf[..n]) {
                        Ok(got) => {
                            for line in got {
                                match hub.apply(*id, &line) {
                                    Ok(()) => changed = true,
                                    Err(e) => {
                                        let reply = serde_json::json!({ "error": e });
                                        let _ = writeln!(stream, "{reply}");
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            let _ = writeln!(stream, "{}", serde_json::json!({ "error": e }));
                            gone.push(*id);
                            break;
                        }
                    },
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(_) => {
                        gone.push(*id);
                        break;
                    }
                }
            }
        }
        for id in gone {
            changed |= self.drop_client(hub, id);
        }
        changed
    }

    /// Writes one line to `client`. A client that cannot take it is dropped.
    pub fn send(&mut self, hub: &mut Hub, client: Client, line: &str) {
        let Some(c) = self.clients.iter_mut().find(|c| c.0 == client) else {
            return;
        };
        // shortcut: a full socket buffer drops the client; actions are small and rare, so only a
        // program that stopped reading hits it
        if writeln!(c.1, "{line}").is_err() {
            self.drop_client(hub, client);
        }
    }

    fn drop_client(&mut self, hub: &mut Hub, client: Client) -> bool {
        self.clients.retain(|c| c.0 != client);
        hub.leave(client)
    }
}
