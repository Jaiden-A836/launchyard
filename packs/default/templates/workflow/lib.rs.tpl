//! @@title@@ keeps a small list of entries on disk and shows it in a browser window.
//!
//! It manages "@@slot.domain.name@@" (@@slot.domain.desc@@), stores them as
//! "@@slot.storage.name@@" (@@slot.storage.desc@@) and finds them with
//! "@@slot.query.name@@" (@@slot.query.desc@@).

@@platform.rust_guard@@

pub mod app;
pub mod gui;

use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Longest accepted title in characters.
pub const TITLE_MAX: usize = @@param.title_max@@;
/// Longest accepted tag in characters.
pub const TAG_MAX: usize = @@param.tag_max@@;
/// Entries shown by `list` unless everything is requested.
pub const LIST_LIMIT: usize = @@param.list_limit@@;
/// Name of the data file inside the data folder.
pub const DATA_FILE: &str = "@@slot.storage.file@@";

/// What can go wrong while reading or changing the list.
#[derive(Debug)]
pub enum StoreError {
    /// The data file could not be read or written.
    Io(io::Error),
    /// The data file contains something that is not a valid entry.
    Parse(String),
    /// A value given by the caller is not acceptable.
    Invalid(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "cannot access the data file: {err}"),
            Self::Parse(msg) => write!(f, "damaged data file: {msg}"),
            Self::Invalid(msg) => f.write_str(msg),
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for StoreError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// One entry of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Unique number, never reused while the entry exists.
    pub id: u32,
    /// Short text of the entry.
    pub title: String,
    /// Label used to group entries.
    pub tag: String,
    /// Importance or quantity, depending on what the list tracks.
    pub priority: u32,
}

impl Item {
    /// Build an entry. Control characters and repeated spaces in the text are
    /// collapsed, over-long text is cut, and an empty tag becomes the default tag.
    pub fn new(id: u32, title: &str, tag: &str, priority: u32) -> Result<Self, StoreError> {
        let title = clean(title, TITLE_MAX);
        if title.is_empty() {
            return Err(StoreError::Invalid("the title must not be empty".into()));
        }
        if priority > MAX_PRIORITY {
            return Err(StoreError::Invalid(format!(
                "{PRIORITY_LABEL} must be between 0 and {MAX_PRIORITY}"
            )));
        }
        let tag = clean(tag.trim_start_matches('#'), TAG_MAX);
        let tag = if tag.is_empty() {
            DEFAULT_TAG.to_owned()
        } else {
            tag
        };
        Ok(Self {
            id,
            title,
            tag,
            priority,
        })
    }
}

fn clean(text: &str, max: usize) -> String {
    let spaced: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let joined = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = joined.chars().take(max).collect();
    cut.trim_end().to_owned()
}

/// The list and the file it lives in.
#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    items: Vec<Item>,
}

impl Store {
    /// Open the list stored at `path`. A missing file is an empty list.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let items = match fs::read_to_string(path) {
            Ok(text) => decode(&text)?,
            Err(err) if err.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(err) => return Err(err.into()),
        };
        Ok(Self {
            path: path.to_path_buf(),
            items,
        })
    }

    /// All entries in the order they were added.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Add an entry and return it. The tag and priority fall back to the defaults.
    pub fn add(&mut self, title: &str, tag: Option<&str>, priority: Option<u32>) -> Result<&Item, StoreError> {
        let id = self.items.iter().map(|item| item.id).max().unwrap_or(0) + 1;
        let item = Item::new(id, title, tag.unwrap_or(DEFAULT_TAG), priority.unwrap_or(DEFAULT_PRIORITY))?;
        self.items.push(item);
        Ok(&self.items[self.items.len() - 1])
    }

    /// Remove the entry with `id`; returns whether it existed.
    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.items.len();
        self.items.retain(|item| item.id != id);
        self.items.len() != before
    }

    /// Write the list to disk. The file is replaced in one step.
    pub fn save(&self) -> Result<(), StoreError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let staging = self.path.with_extension("tmp");
        fs::write(&staging, encode(&self.items))?;
        fs::rename(&staging, &self.path)?;
        Ok(())
    }
}

@@> domain@@

@@> storage@@

@@> query@@

/// Exercise add, query, remove and reload inside `dir`; used by `--smoke`.
pub fn smoke(dir: &Path) -> Result<String, StoreError> {
    let mut store = Store::open(&dir.join(DATA_FILE))?;
    store.add("first item", Some("smoke"), Some(1))?;
    store.add("second item", Some("smoke"), Some(2))?;
    store.save()?;

    let mut store = Store::open(&dir.join(DATA_FILE))?;
    let stored = store.items().len();
    let matched = query(store.items(), SMOKE_ARG).len();
    let removed = store.remove(1);
    if stored != 2 || matched == 0 || !removed {
        return Err(StoreError::Invalid(format!(
            "self check failed: stored={stored} matched={matched} removed={removed}"
        )));
    }
    Ok(format!("stored={stored} matched={matched} removed={removed}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("@@slug@@-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    fn sample() -> Vec<Item> {
        vec![
            Item::new(1, "first item", "smoke", 1).expect("valid"),
            Item::new(2, "pipes | quotes \" back\\slash tab\t unicode é日本", "mixed", 2).expect("valid"),
        ]
    }

    #[test]
    fn encoding_round_trips_awkward_text() {
        let items = sample();
        assert_eq!(decode(&encode(&items)).expect("decodes"), items);
        assert_eq!(decode("").expect("empty"), Vec::new());
    }

    #[test]
    fn damaged_files_are_reported_not_ignored() {
        assert!(matches!(decode("this is not a record\n"), Err(StoreError::Parse(_))));
    }

    #[test]
    fn items_are_cleaned_and_validated() {
        let item = Item::new(1, "  spaced \t out \n", "", 0).expect("valid");
        assert_eq!(item.title, "spaced out");
        assert_eq!(item.tag, DEFAULT_TAG);
        assert!(Item::new(1, "   ", "x", 0).is_err());
        assert!(Item::new(1, "x", "x", MAX_PRIORITY + 1).is_err());
        let long = "x".repeat(TITLE_MAX + 10);
        assert_eq!(Item::new(1, &long, "x", 0).expect("valid").title.chars().count(), TITLE_MAX);
    }

    #[test]
    fn ids_grow_and_removal_works() {
        let dir = scratch("ids");
        let mut store = Store::open(&dir.join(DATA_FILE)).expect("opens");
        let first = store.add("one", None, None).expect("adds").id;
        let second = store.add("two", None, None).expect("adds").id;
        assert_eq!((first, second), (1, 2));
        assert!(store.remove(first));
        assert!(!store.remove(first));
        assert_eq!(store.add("three", None, None).expect("adds").id, 3);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn saved_lists_reload_unchanged() {
        let dir = scratch("reload");
        let path = dir.join("nested").join(DATA_FILE);
        let mut store = Store::open(&path).expect("opens");
        store.add("kept", Some("work"), Some(1)).expect("adds");
        store.save().expect("saves");
        let reloaded = Store::open(&path).expect("reopens");
        assert_eq!(reloaded.items(), store.items());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn queries_match_the_sample_data() {
        let items = sample();
        assert!(!query(&items, SMOKE_ARG).is_empty());
    }

    #[test]
    fn describe_mentions_the_title() {
        let items = sample();
        assert!(describe(&items[0]).contains("first item"));
    }

    #[test]
    fn smoke_check_passes() {
        let dir = scratch("smoke");
        assert!(smoke(&dir).is_ok());
        fs::remove_dir_all(dir).ok();
    }
}
