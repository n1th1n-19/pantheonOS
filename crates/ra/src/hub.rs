//! Surfaces from several clients (a file, programs on Ra's socket), each owning what it created.

use serde_json::Value;

/// Who sent a message: 0 for the file given on the command line, then one number per connection.
pub type Client = u64;

#[derive(Default)]
pub struct Hub {
    surfaces: a2ui::Surfaces,
    /// Surface id and owner, oldest first; the last one is on screen.
    owners: Vec<(String, Client)>,
}

impl Hub {
    /// Applies one A2UI message from `client`. A client may change or delete only the surfaces it
    /// created, so one program cannot rewrite another's buttons. On error nothing changes.
    pub fn apply(&mut self, client: Client, line: &str) -> Result<(), String> {
        let msg: Value = serde_json::from_str(line).map_err(|e| format!("not JSON: {e}"))?;
        let target = |kind: &str| msg.get(kind)?.get("surfaceId")?.as_str().map(String::from);
        let created = target("createSurface");
        let deleted = target("deleteSurface");
        let changed = deleted
            .clone()
            .or_else(|| target("updateComponents"))
            .or_else(|| target("updateDataModel"));
        if let Some(id) = &changed
            && let Some(owner) = self.owner(id)
            && owner != client
        {
            return Err(format!("surface {id} belongs to another program"));
        }
        self.surfaces.apply(line)?;
        if let Some(id) = created {
            self.owners.push((id, client));
        }
        if let Some(id) = deleted {
            self.owners.retain(|(s, _)| *s != id);
        }
        Ok(())
    }

    /// The surface on screen: the newest one.
    pub fn shown(&self) -> Option<&str> {
        self.owners.last().map(|(s, _)| s.as_str())
    }

    pub fn owner(&self, surface: &str) -> Option<Client> {
        self.owners.iter().find(|(s, _)| s == surface).map(|o| o.1)
    }

    pub fn get(&self, surface: &str) -> Option<&a2ui::Surface> {
        self.surfaces.get(surface)
    }

    pub fn get_mut(&mut self, surface: &str) -> Option<&mut a2ui::Surface> {
        self.surfaces.get_mut(surface)
    }

    /// The client is gone: so are its surfaces. True when it had any.
    pub fn leave(&mut self, client: Client) -> bool {
        let gone: Vec<String> = self
            .owners
            .iter()
            .filter(|o| o.1 == client)
            .map(|o| o.0.clone())
            .collect();
        let any = !gone.is_empty();
        for id in gone {
            let msg = serde_json::json!({"version": "v0.9.1", "deleteSurface": {"surfaceId": id}});
            // cannot fail: the surface exists and belongs to this client
            let _ = self.apply(client, &msg.to_string());
        }
        any
    }
}

/// Splits a byte stream into lines.
#[derive(Default)]
pub struct Lines {
    buf: Vec<u8>,
}

impl Lines {
    /// Adds `bytes` and returns the complete, non-blank lines. Errors when a line grows past the
    /// A2UI message limit; the connection should be closed then.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<String>, String> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(i) = self.buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=i).collect();
            let line = String::from_utf8_lossy(&line[..i]).trim().to_string();
            if !line.is_empty() {
                out.push(line);
            }
        }
        if self.buf.len() > a2ui::MAX_MESSAGE {
            return Err(format!("line longer than {} bytes", a2ui::MAX_MESSAGE));
        }
        Ok(out)
    }
}
