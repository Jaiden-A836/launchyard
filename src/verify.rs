//! Re-checking a folder of generated projects against the uniqueness rules.
//!
//! [`verify_collection`] reads every `launchyard.json` below a folder, recomputes
//! the content fingerprints from the files on disk and reports repeated names,
//! repeated code, projects edited since generation and projects missing from the
//! registry.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Error, Result};
use crate::factory::{read_manifest, MANIFEST_FILE};
use crate::fingerprint::{self, SourceFile};
use crate::names;
use crate::registry::Registry;

/// Outcome of [`verify_collection`].
#[derive(Debug, Clone, Default, Serialize)]
pub struct Verification {
    /// Projects that were examined.
    pub projects: usize,
    /// Groups of folders that share a project name.
    pub duplicate_names: Vec<Vec<String>>,
    /// Groups of folders whose code is identical apart from the name.
    pub duplicate_code: Vec<Vec<String>>,
    /// Folders whose files no longer match their recorded fingerprint.
    pub modified: Vec<String>,
    /// Folders with a damaged manifest or missing files.
    pub unreadable: Vec<String>,
    /// Folders that are not in the registry (only checked when one is given).
    pub unregistered: Vec<String>,
}

impl Verification {
    /// `true` when every project is unique and unchanged.
    pub fn is_clean(&self) -> bool {
        self.duplicate_names.is_empty()
            && self.duplicate_code.is_empty()
            && self.modified.is_empty()
            && self.unreadable.is_empty()
            && self.unregistered.is_empty()
    }
}

/// Check every generated project directly inside `root` (and `root` itself).
pub fn verify_collection(root: &Path, registry: Option<&Registry>) -> Result<Verification> {
    let mut result = Verification::default();
    let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut by_code: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for dir in project_dirs(root)? {
        let label = dir.display().to_string();
        let manifest = match read_manifest(&dir) {
            Ok(manifest) => manifest,
            Err(_) => {
                result.unreadable.push(label);
                continue;
            }
        };
        result.projects += 1;
        by_name
            .entry(names::canonical(&manifest.spec.slug))
            .or_default()
            .push(label.clone());

        let Some(files) = read_files(&dir, &manifest.files) else {
            result.unreadable.push(label);
            continue;
        };
        let actual = fingerprint::fingerprint(&files, &manifest.spec.slug, &manifest.spec.title);
        if actual != manifest.fingerprint {
            result.modified.push(label.clone());
        }
        by_code.entry(actual).or_default().push(label.clone());

        if let Some(registry) = registry {
            if !registry.has_name(&manifest.spec.slug) {
                result.unregistered.push(label);
            }
        }
    }
    result.duplicate_names = groups_with_repeats(by_name);
    result.duplicate_code = groups_with_repeats(by_code);
    Ok(result)
}

fn groups_with_repeats(groups: BTreeMap<String, Vec<String>>) -> Vec<Vec<String>> {
    groups.into_values().filter(|g| g.len() > 1).collect()
}

fn project_dirs(root: &Path) -> Result<Vec<PathBuf>> {
    if !root.is_dir() {
        return Err(Error::invalid(format!(
            "folder not found: {}",
            root.display()
        )));
    }
    let mut dirs = Vec::new();
    if root.join(MANIFEST_FILE).is_file() {
        dirs.push(root.to_path_buf());
    }
    for entry in fs::read_dir(root).map_err(|e| Error::io(root, e))? {
        let path = entry.map_err(|e| Error::io(root, e))?.path();
        if path.join(MANIFEST_FILE).is_file() {
            dirs.push(path);
        }
    }
    dirs.sort();
    Ok(dirs)
}

fn read_files(dir: &Path, relative: &[String]) -> Option<Vec<SourceFile>> {
    relative
        .iter()
        .map(|path| {
            fs::read_to_string(dir.join(path))
                .ok()
                .map(|content| SourceFile {
                    path: path.clone(),
                    content,
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::factory::{Factory, GenerateOptions};
    use crate::pack::Pack;

    fn generate(dir: &Path, genre: &str, count: usize) -> Registry {
        let pack = Pack::builtin().unwrap();
        let mut registry = Registry::in_memory();
        let mut options = GenerateOptions::new(genre, dir);
        options.count = count;
        options.edition = Some("rust-web".into());
        options.author = Some("Test".into());
        Factory::new(&pack, &mut registry)
            .generate(&options)
            .unwrap();
        registry
    }

    #[test]
    fn fresh_batches_verify_clean() {
        let dir = tempfile::tempdir().unwrap();
        let registry = generate(dir.path(), "utility", 6);
        let result = verify_collection(dir.path(), Some(&registry)).unwrap();
        assert_eq!(result.projects, 6);
        assert!(result.is_clean(), "{result:?}");
    }

    #[test]
    fn edited_projects_are_flagged() {
        let dir = tempfile::tempdir().unwrap();
        generate(dir.path(), "utility", 2);
        let victim = project_dirs(dir.path()).unwrap().remove(0);
        let lib = victim.join("src/lib.rs");
        let text = fs::read_to_string(&lib).unwrap();
        fs::write(&lib, format!("{text}\n// edited\n")).unwrap();
        let result = verify_collection(dir.path(), None).unwrap();
        assert_eq!(result.modified.len(), 1);
    }

    #[test]
    fn copied_projects_are_reported_as_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        generate(dir.path(), "utility", 1);
        let original = project_dirs(dir.path()).unwrap().remove(0);
        let copy = dir.path().join("copy-of-it");
        fs::create_dir_all(copy.join("src")).unwrap();
        let manifest = crate::factory::read_manifest(&original).unwrap();
        let mut copied = manifest.files.clone();
        copied.push("launchyard.json".to_owned());
        for file in &copied {
            if let Some(parent) = copy.join(file).parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::copy(original.join(file), copy.join(file)).unwrap();
        }
        let result = verify_collection(dir.path(), None).unwrap();
        assert_eq!(result.duplicate_names.len(), 1);
        assert_eq!(result.duplicate_code.len(), 1);
    }

    #[test]
    fn unknown_projects_are_reported_when_a_registry_is_given() {
        let dir = tempfile::tempdir().unwrap();
        generate(dir.path(), "utility", 1);
        let empty = Registry::in_memory();
        let result = verify_collection(dir.path(), Some(&empty)).unwrap();
        assert_eq!(result.unregistered.len(), 1);
    }

    #[test]
    fn missing_folders_are_invalid_input() {
        assert!(verify_collection(Path::new("/definitely/not/here"), None).is_err());
    }
}
