//! Component packs: the data that describes what the factory can build.
//!
//! A pack is a folder with a `pack.json` catalog and a `templates/` tree:
//!
//! ```text
//! pack.json
//! templates/
//!   <genre>/<file>.tpl              whole-file templates listed under `files`
//!   <genre>/<slot>/<component>.snip snippets inserted with `@@> slot@@`
//! ```
//!
//! The built-in pack ships inside the binary. Any other pack can be loaded with
//! [`Pack::from_dir`], which makes new genres, components and files a data change
//! instead of a code change.

mod builtin;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component as PathPart, Path};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::template;

/// Inclusive range of an integer tunable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParamRange {
    /// Smallest value.
    pub min: i64,
    /// Largest value.
    pub max: i64,
}

/// A selectable component of a slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentDef {
    /// Stable identifier (`[a-z][a-z0-9_]*`).
    pub id: String,
    /// Human readable name.
    pub name: String,
    /// One line description.
    pub desc: String,
    /// Extra catalog data such as theme colours.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One file the factory writes for a genre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTemplate {
    /// Template path relative to the pack's `templates/` folder.
    pub template: String,
    /// Output path relative to the project root.
    pub output: String,
}

/// A family of projects built from the same slots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Genre {
    /// Human readable label.
    pub label: String,
    /// Description template (rendered, at most 350 characters).
    pub description: String,
    /// Words used as the second half of generated project names.
    pub nouns: Vec<String>,
    /// Integer tunables sampled per project.
    #[serde(default)]
    pub params: BTreeMap<String, ParamRange>,
    /// Interchangeable components per slot.
    pub slots: BTreeMap<String, Vec<ComponentDef>>,
    /// Files written for every project of this genre.
    pub files: Vec<FileTemplate>,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    name: String,
    version: String,
    #[serde(default = "default_language")]
    language: String,
    genres: BTreeMap<String, Genre>,
}

fn default_language() -> String {
    "rust".to_owned()
}

/// A validated catalog plus its templates.
#[derive(Debug, Clone)]
pub struct Pack {
    /// Pack name.
    pub name: String,
    /// Pack version.
    pub version: String,
    /// Language of the projects this pack generates.
    pub language: String,
    /// Genres by key.
    pub genres: BTreeMap<String, Genre>,
    templates: BTreeMap<String, String>,
}

impl Pack {
    /// The pack bundled with launchyard.
    pub fn builtin() -> Result<Self> {
        let templates = builtin::TEMPLATES
            .iter()
            .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
            .collect();
        Self::assemble(builtin::MANIFEST, templates)
    }

    /// Load and validate a pack from a folder.
    pub fn from_dir(dir: &Path) -> Result<Self> {
        let manifest_path = dir.join("pack.json");
        let manifest =
            fs::read_to_string(&manifest_path).map_err(|e| Error::io(&manifest_path, e))?;
        let mut templates = BTreeMap::new();
        let root = dir.join("templates");
        if root.is_dir() {
            collect_templates(&root, &root, &mut templates)?;
        }
        Self::assemble(&manifest, templates)
    }

    fn assemble(manifest: &str, templates: BTreeMap<String, String>) -> Result<Self> {
        let parsed: Manifest =
            serde_json::from_str(manifest).map_err(|e| Error::Pack(format!("pack.json: {e}")))?;
        let pack = Self {
            name: parsed.name,
            version: parsed.version,
            language: parsed.language,
            genres: parsed.genres,
            templates,
        };
        pack.validate()?;
        Ok(pack)
    }

    /// Text of a template by its path inside `templates/`.
    pub fn template(&self, path: &str) -> Option<&str> {
        self.templates.get(path).map(String::as_str)
    }

    /// Snippet for a component, if the pack provides one.
    pub fn snippet(&self, genre: &str, slot: &str, id: &str) -> Option<&str> {
        self.template(&format!("{genre}/{slot}/{id}.snip"))
    }

    /// Genre by key.
    pub fn genre(&self, key: &str) -> Result<&Genre> {
        self.genres.get(key).ok_or_else(|| {
            let known: Vec<&str> = self.genres.keys().map(String::as_str).collect();
            Error::invalid(format!(
                "unknown genre '{key}' (available: {})",
                known.join(", ")
            ))
        })
    }

    /// Check the pack for structural problems.
    pub fn validate(&self) -> Result<()> {
        if self.genres.is_empty() {
            return Err(Error::Pack("pack defines no genres".into()));
        }
        for (key, genre) in &self.genres {
            self.validate_genre(key, genre)?;
        }
        Ok(())
    }

    fn validate_genre(&self, key: &str, genre: &Genre) -> Result<()> {
        let fail = |msg: String| Err(Error::Pack(format!("genre '{key}': {msg}")));
        if !is_identifier(key) {
            return fail("key must match [a-z][a-z0-9_]*".into());
        }
        if genre.nouns.is_empty() {
            return fail("needs at least one noun".into());
        }
        if genre.nouns.iter().any(|n| !is_word(n)) {
            return fail("nouns must be lowercase ASCII letters".into());
        }
        if genre.slots.is_empty() || genre.files.is_empty() {
            return fail("needs at least one slot and one file".into());
        }
        for (name, range) in &genre.params {
            if !is_identifier(name) || range.min > range.max {
                return fail(format!("parameter '{name}' is invalid"));
            }
        }
        for (slot, options) in &genre.slots {
            if !is_identifier(slot) || options.is_empty() {
                return fail(format!("slot '{slot}' is invalid or empty"));
            }
            let mut seen: Vec<&str> = Vec::new();
            for option in options {
                if !is_identifier(&option.id) || seen.contains(&option.id.as_str()) {
                    return fail(format!(
                        "slot '{slot}' has a bad or duplicate id '{}'",
                        option.id
                    ));
                }
                seen.push(&option.id);
            }
        }
        let mut included: Vec<String> = Vec::new();
        for file in &genre.files {
            if !is_safe_relative(&file.output) {
                return fail(format!(
                    "output path '{}' must be relative and stay inside the project",
                    file.output
                ));
            }
            let text = self.template(&file.template).ok_or_else(|| {
                Error::Pack(format!(
                    "genre '{key}': missing template '{}'",
                    file.template
                ))
            })?;
            for slot in template::included_slots(text)? {
                if !included.contains(&slot) {
                    included.push(slot);
                }
            }
        }
        for slot in &included {
            let options = genre.slots.get(slot).ok_or_else(|| {
                Error::Pack(format!(
                    "genre '{key}': templates include unknown slot '{slot}'"
                ))
            })?;
            for option in options {
                if self.snippet(key, slot, &option.id).is_none() {
                    return fail(format!("missing snippet {key}/{slot}/{}.snip", option.id));
                }
            }
        }
        Ok(())
    }
}

fn collect_templates(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) -> Result<()> {
    for entry in fs::read_dir(dir).map_err(|e| Error::io(dir, e))? {
        let path = entry.map_err(|e| Error::io(dir, e))?.path();
        if path.is_dir() {
            collect_templates(root, &path, out)?;
        } else if let Ok(relative) = path.strip_prefix(root) {
            let key = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let text = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
            out.insert(key, text);
        }
    }
    Ok(())
}

/// `[a-z][a-z0-9_]*`
pub fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_lowercase())
}

fn is_safe_relative(path: &str) -> bool {
    let path = Path::new(path);
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, PathPart::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_pack_is_valid() {
        let pack = Pack::builtin().expect("built-in pack validates");
        assert!(pack.genres.contains_key("arcade"));
        assert!(pack.genres.contains_key("productivity"));
        assert!(pack.genres.contains_key("utility"));
    }

    #[test]
    fn builtin_template_list_matches_the_files_on_disk() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("packs/default/templates");
        let mut on_disk = BTreeMap::new();
        collect_templates(&root, &root, &mut on_disk).unwrap();
        let bundled: Vec<&str> = builtin::TEMPLATES.iter().map(|(p, _)| *p).collect();
        let disk: Vec<&str> = on_disk.keys().map(String::as_str).collect();
        let mut sorted = bundled.clone();
        sorted.sort_unstable();
        assert_eq!(
            sorted, disk,
            "update src/pack/builtin.rs when templates change"
        );
    }

    #[test]
    fn bundled_rng_template_matches_the_library_rng() {
        assert_eq!(
            builtin::TEMPLATES
                .iter()
                .find(|(path, _)| *path == "shared/rng.rs.tpl")
                .map(|(_, text)| *text),
            Some(include_str!("rng.rs"))
        );
    }

    #[test]
    fn identifiers_and_paths_are_checked() {
        assert!(is_identifier("grid_step2"));
        assert!(!is_identifier("Grid"));
        assert!(!is_identifier("1grid"));
        assert!(is_safe_relative("src/main.rs"));
        assert!(!is_safe_relative("../evil"));
        assert!(!is_safe_relative("/abs"));
        assert!(!is_safe_relative(""));
    }

    #[test]
    fn missing_snippet_is_reported() {
        let manifest = r#"{"name":"t","version":"1","genres":{"g":{
            "label":"G","description":"d","nouns":["box"],
            "slots":{"s":[{"id":"a","name":"A","desc":"a"}]},
            "files":[{"template":"g/main.tpl","output":"src/main.rs"}]}}}"#;
        let mut templates = BTreeMap::new();
        templates.insert("g/main.tpl".to_owned(), "@@> s@@".to_owned());
        let err = Pack::assemble(manifest, templates).unwrap_err();
        assert!(err.to_string().contains("missing snippet"));
    }

    #[test]
    fn escaping_output_paths_are_rejected() {
        let manifest = r#"{"name":"t","version":"1","genres":{"g":{
            "label":"G","description":"d","nouns":["box"],
            "slots":{"s":[{"id":"a","name":"A","desc":"a"}]},
            "files":[{"template":"g/main.tpl","output":"../main.rs"}]}}}"#;
        let mut templates = BTreeMap::new();
        templates.insert("g/main.tpl".to_owned(), "x".to_owned());
        assert!(Pack::assemble(manifest, templates).is_err());
    }

    #[test]
    fn unknown_genre_lists_alternatives() {
        let pack = Pack::builtin().unwrap();
        let err = pack.genre("nope").unwrap_err().to_string();
        assert!(err.contains("arcade"));
    }
}
