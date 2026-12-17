//! Content fingerprints that decide whether two projects are "the same code".
//!
//! The project's own name is replaced by a placeholder before hashing, so two
//! projects that differ only by name still produce the same fingerprint and are
//! rejected as duplicates by the registry.

use sha2::{Digest, Sha256};

/// A file path with its text content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    /// Path relative to the project root, using `/` separators.
    pub path: String,
    /// File content.
    pub content: String,
}

/// Replace every spelling of the project name with a fixed placeholder.
pub fn normalize(content: &str, slug: &str, title: &str) -> String {
    let snake = slug.replace('-', "_");
    let upper = snake.to_ascii_uppercase();
    content
        .replace("\r\n", "\n")
        .replace(title, "@TITLE@")
        .replace(slug, "@SLUG@")
        .replace(&upper, "@UPPER@")
        .replace(&snake, "@SNAKE@")
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Hex SHA-256 over all files, independent of file order and of the project name.
pub fn fingerprint(files: &[SourceFile], slug: &str, title: &str) -> String {
    let mut normalized: Vec<(String, String)> = files
        .iter()
        .map(|f| (f.path.clone(), normalize(&f.content, slug, title)))
        .collect();
    normalized.sort();
    let mut hasher = Sha256::new();
    for (path, content) in &normalized {
        hasher.update(path.len().to_le_bytes());
        hasher.update(path.as_bytes());
        hasher.update(content.len().to_le_bytes());
        hasher.update(content.as_bytes());
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, content: &str) -> SourceFile {
        SourceFile {
            path: path.into(),
            content: content.into(),
        }
    }

    #[test]
    fn name_differences_do_not_change_the_fingerprint() {
        let a = [file(
            "src/main.rs",
            "fn main() { println!(\"Amber Orbit amber-orbit amber_orbit AMBER_ORBIT\"); }",
        )];
        let b = [file(
            "src/main.rs",
            "fn main() { println!(\"Iron Desk iron-desk iron_desk IRON_DESK\"); }",
        )];
        assert_eq!(
            fingerprint(&a, "amber-orbit", "Amber Orbit"),
            fingerprint(&b, "iron-desk", "Iron Desk")
        );
    }

    #[test]
    fn code_differences_change_the_fingerprint() {
        let a = [file("a.rs", "let x = 1;")];
        let b = [file("a.rs", "let x = 2;")];
        assert_ne!(fingerprint(&a, "n", "N"), fingerprint(&b, "n", "N"));
    }

    #[test]
    fn file_order_and_line_endings_do_not_matter() {
        let a = [file("a", "1\r\n2"), file("b", "3")];
        let b = [file("b", "3"), file("a", "1\n2")];
        assert_eq!(fingerprint(&a, "n", "N"), fingerprint(&b, "n", "N"));
    }

    #[test]
    fn moving_text_between_files_changes_the_fingerprint() {
        let a = [file("a", "xy"), file("b", "")];
        let b = [file("a", "x"), file("b", "y")];
        assert_ne!(fingerprint(&a, "n", "N"), fingerprint(&b, "n", "N"));
    }
}
