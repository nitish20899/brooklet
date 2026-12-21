//! Where everything is kept: plain JSON files in one folder on this computer, readable only by this user.
//! Keys you type into Settings (Plaid, AI providers) go in secrets.json, apart from everything else. They
//! are plain text in that file, which only your user account can read.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::error::{Fail, Res};
use crate::js;

#[derive(Debug, Clone)]
pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Store { dir: dir.into() }
    }

    /// A file's contents, or `None` when there is no such file yet.
    pub fn read(&self, name: &str) -> Res<Option<Value>> {
        let text = match fs::read(self.dir.join(name)) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(Fail::internal(format!("Could not read {name}: {e}"))),
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| Fail::internal(format!("Could not read {name}: {e}")))
    }

    /// A file's contents, or `fallback` when there is no such file yet.
    pub fn read_or(&self, name: &str, fallback: Value) -> Res<Value> {
        Ok(self.read(name)?.unwrap_or(fallback))
    }

    /// A file that holds a list, such as items.json. Anything else in it is read as an empty list.
    pub fn list(&self, name: &str) -> Res<Vec<Value>> {
        Ok(match self.read(name)? {
            Some(Value::Array(a)) => a,
            _ => Vec::new(),
        })
    }

    /// A file that holds named entries, such as transactions.json.
    pub fn map(&self, name: &str) -> Res<Map<String, Value>> {
        Ok(match self.read(name)? {
            Some(Value::Object(o)) => o,
            _ => Map::new(),
        })
    }

    /// Written to a temporary file first and then moved into place, so a crash never leaves half a file.
    pub fn write(&self, name: &str, value: &Value) -> Res<()> {
        let fail = |e: std::io::Error| Fail::internal(format!("Could not write {name}: {e}"));
        make_private_dir(&self.dir).map_err(fail)?;
        let file = self.dir.join(name);
        let tmp = self.dir.join(format!("{name}.{}.tmp", std::process::id()));
        let text = js::stringify(value);
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut out = options.open(&tmp).map_err(fail)?;
        out.write_all(text.as_bytes()).map_err(fail)?;
        drop(out);
        fs::rename(&tmp, &file).map_err(fail)
    }

    pub fn write_list(&self, name: &str, list: Vec<Value>) -> Res<()> {
        self.write(name, &Value::Array(list))
    }

    pub fn write_map(&self, name: &str, map: Map<String, Value>) -> Res<()> {
        self.write(name, &Value::Object(map))
    }

    pub fn remove(&self, name: &str) -> Res<()> {
        match fs::remove_file(self.dir.join(name)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(Fail::internal(format!("Could not remove {name}: {e}"))),
        }
    }

    // ---------- secrets ----------

    pub fn secret(&self, name: &str) -> Res<String> {
        let all = self.read_or("secrets.json", js::object())?;
        Ok(js::at(js::at(&all, name), "plain")
            .as_str()
            .unwrap_or("")
            .to_string())
    }

    /// Saves a key. An empty one removes what was saved under that name.
    pub fn set_secret(&self, name: &str, value: &str) -> Res<()> {
        let text = js::trim(value);
        let mut all = self.map("secrets.json")?;
        if text.is_empty() {
            all.shift_remove(name);
        } else {
            all.insert(name.to_string(), json!({ "plain": text }));
        }
        self.write_map("secrets.json", all)
    }

    pub fn clear_secrets(&self) -> Res<()> {
        self.remove("secrets.json")
    }

    pub fn has_secret(&self, name: &str) -> Res<bool> {
        Ok(!self.secret(name)?.is_empty())
    }

    /// Whether keys are kept encrypted. This server keeps them as plain text in a private file.
    pub fn encrypted(&self) -> bool {
        false
    }
}

/// A folder only this user can open, with any missing folders above it.
pub fn make_private_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)
}
