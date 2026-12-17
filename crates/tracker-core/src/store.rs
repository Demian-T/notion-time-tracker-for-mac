use crate::{Document, DOC_VERSION};
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    Parse,
    Version,
}

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Result<Document, StoreError> {
        let raw = match fs::read(&self.path) {
            Ok(raw) => raw,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Document::empty()),
            Err(err) => return Err(StoreError::Io(err)),
        };
        if raw.iter().all(|b| b.is_ascii_whitespace()) {
            return Ok(Document::empty());
        }
        let doc: Document = serde_json::from_slice(&raw).map_err(|_| StoreError::Parse)?;
        if doc.version != DOC_VERSION {
            return Err(StoreError::Version);
        }
        Ok(doc)
    }

    pub fn save(&self, doc: &Document) -> Result<(), StoreError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(StoreError::Io)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let json = serde_json::to_vec_pretty(doc).map_err(|_| StoreError::Parse)?;
        {
            let mut file = File::create(&tmp).map_err(StoreError::Io)?;
            file.write_all(&json).map_err(StoreError::Io)?;
            file.sync_all().map_err(StoreError::Io)?;
        }
        fs::rename(&tmp, &self.path).map_err(StoreError::Io)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OpenTask, Session};

    #[test]
    fn roundtrip_is_atomic_and_a_missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        assert!(store.load().unwrap().session.open.is_none());

        let mut doc = Document::empty();
        doc.session = Session {
            open: Some(OpenTask {
                entry_id: "00000000-0000-4000-8000-000000000009".into(),
                project_id: "00000000-0000-4000-8000-000000000002".into(),
                project_name: "Atlas".into(),
                project_url: "https://www.notion.so/00000000000040008000000000000002".into(),
                who: "00000000-0000-4000-8000-000000000001".into(),
                start_ms: 10,
                beat_ms: 20,
                alerted: false,
            }),
            ..Session::empty()
        };
        store.save(&doc).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.session.open.unwrap().beat_ms, 20);
        assert!(!dir.path().join("state.json.tmp").exists());
    }

    #[test]
    fn a_token_in_the_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        fs::write(
            &path,
            r#"{"version":1,"token":"nope","config":{},"session":{}}"#,
        )
        .unwrap();
        let err = Store::new(&path).load();
        assert!(matches!(err, Err(StoreError::Parse)));
    }
}
