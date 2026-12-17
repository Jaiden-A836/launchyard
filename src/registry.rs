//! Persistent record of everything launchyard has produced.
//!
//! The registry is what guarantees that no two projects share a name or the same
//! code. It is a JSON file that is rewritten atomically after every change.
//! Concurrent writers are not coordinated: run one generator per registry file.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::fsutil;
use crate::names;

/// Genre value used for names that were reserved by hand.
pub const RESERVED_GENRE: &str = "reserved";

/// One produced or reserved project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Project name in kebab case.
    pub name: String,
    /// Genre key, or [`RESERVED_GENRE`].
    pub genre: String,
    /// Component combination (see [`crate::model::ProjectSpec::signature`]).
    #[serde(default)]
    pub signature: String,
    /// Content fingerprint; empty for reserved names.
    #[serde(default)]
    pub fingerprint: String,
    /// Seed used to produce the project.
    #[serde(default)]
    pub seed: u64,
    /// Folder the project was written to.
    #[serde(default)]
    pub path: String,
    /// Creation time in seconds since the Unix epoch.
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    version: u32,
    entries: Vec<Entry>,
}

/// Registry of known names and fingerprints.
#[derive(Debug, Default)]
pub struct Registry {
    path: Option<PathBuf>,
    entries: BTreeMap<String, Entry>,
}

impl Registry {
    /// A registry that lives only in memory (nothing is saved).
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// Open the registry stored at `path`; a missing file gives an empty registry.
    pub fn open(path: &Path) -> Result<Self> {
        let mut registry = Self {
            path: Some(path.to_path_buf()),
            entries: BTreeMap::new(),
        };
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(registry),
            Err(e) => return Err(Error::io(path, e)),
        };
        let stored: Stored = serde_json::from_str(&text)
            .map_err(|e| Error::Registry(format!("{}: {e}", path.display())))?;
        for entry in stored.entries {
            registry
                .entries
                .insert(names::canonical(&entry.name), entry);
        }
        Ok(registry)
    }

    /// Default registry location for an output folder.
    pub fn default_path(out_dir: &Path) -> PathBuf {
        out_dir.join(".launchyard").join("registry.json")
    }

    /// Whether a name (compared case- and separator-insensitively) is taken.
    pub fn has_name(&self, name: &str) -> bool {
        self.entries.contains_key(&names::canonical(name))
    }

    /// Whether a content fingerprint is already recorded.
    pub fn has_fingerprint(&self, fingerprint: &str) -> bool {
        !fingerprint.is_empty() && self.entries.values().any(|e| e.fingerprint == fingerprint)
    }

    /// Whether a component combination was already produced.
    pub fn has_signature(&self, signature: &str) -> bool {
        !signature.is_empty() && self.entries.values().any(|e| e.signature == signature)
    }

    /// Record a project. Fails if its name or fingerprint is already present.
    pub fn insert(&mut self, entry: Entry) -> Result<()> {
        if self.has_name(&entry.name) {
            return Err(Error::Registry(format!(
                "name '{}' is already registered",
                entry.name
            )));
        }
        if self.has_fingerprint(&entry.fingerprint) {
            return Err(Error::Registry(format!(
                "'{}' has the same code as an existing project",
                entry.name
            )));
        }
        self.entries.insert(names::canonical(&entry.name), entry);
        Ok(())
    }

    /// Reserve a name without a project, so the factory never uses it.
    pub fn reserve(&mut self, name: &str) -> Result<()> {
        names::validate(name)?;
        self.insert(Entry {
            name: name.to_owned(),
            genre: RESERVED_GENRE.to_owned(),
            signature: String::new(),
            fingerprint: String::new(),
            seed: 0,
            path: String::new(),
            created_at: fsutil::unix_seconds(),
        })
    }

    /// All entries ordered by name.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.values()
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the registry has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Write the registry to disk (no-op for in-memory registries).
    pub fn save(&self) -> Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let stored = Stored {
            version: 1,
            entries: self.entries.values().cloned().collect(),
        };
        let mut text = serde_json::to_string_pretty(&stored)?;
        text.push('\n');
        fsutil::write_atomic(path, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, fingerprint: &str) -> Entry {
        Entry {
            name: name.into(),
            genre: "arcade".into(),
            signature: "arcade:a=b".into(),
            fingerprint: fingerprint.into(),
            seed: 1,
            path: String::new(),
            created_at: 0,
        }
    }

    #[test]
    fn rejects_duplicate_names_in_any_spelling() {
        let mut registry = Registry::in_memory();
        registry.insert(entry("amber-orbit", "f1")).unwrap();
        assert!(registry.insert(entry("Amber_Orbit", "f2")).is_err());
    }

    #[test]
    fn rejects_duplicate_fingerprints() {
        let mut registry = Registry::in_memory();
        registry.insert(entry("a-one", "same")).unwrap();
        assert!(registry.insert(entry("b-two", "same")).is_err());
        assert!(registry.has_signature("arcade:a=b"));
    }

    #[test]
    fn reserved_names_block_reuse() {
        let mut registry = Registry::in_memory();
        registry.reserve("taken-name").unwrap();
        assert!(registry.has_name("taken-name"));
        assert!(registry.reserve("Taken_Name").is_err());
        assert!(registry.reserve("std").is_err());
        registry.reserve("other-name").unwrap();
        assert_eq!(registry.len(), 2);
    }

    #[test]
    fn saves_and_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let path = Registry::default_path(dir.path());
        let mut registry = Registry::open(&path).unwrap();
        assert!(registry.is_empty());
        registry.insert(entry("amber-orbit", "f1")).unwrap();
        registry.save().unwrap();

        let reloaded = Registry::open(&path).unwrap();
        assert!(reloaded.has_name("amber-orbit"));
        assert!(reloaded.has_fingerprint("f1"));
        assert_eq!(reloaded.entries().count(), 1);
    }

    #[test]
    fn corrupt_files_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("registry.json");
        fs::write(&path, "{not json").unwrap();
        assert!(matches!(Registry::open(&path), Err(Error::Registry(_))));
    }
}
