//! Project name generation and validation.
//!
//! Names are `adjective-noun` pairs. Collisions are resolved by the caller (the
//! factory checks the registry); when every pair is taken the generator appends a
//! pronounceable suffix, so the name space never runs out.

use crate::error::{Error, Result};
use crate::rng::Rng;

const ADJECTIVES: &[&str] = &[
    "amber", "arctic", "azure", "bold", "brisk", "cobalt", "copper", "crimson", "crisp", "dawn",
    "deep", "drift", "ember", "fable", "fern", "flint", "frost", "gilded", "glacial", "granite",
    "halcyon", "harbor", "hazel", "indigo", "iron", "ivory", "jade", "keen", "lunar", "maple",
    "marble", "mellow", "mint", "misty", "nimble", "nova", "oaken", "onyx", "opal", "pearl",
    "pine", "polar", "pulse", "quartz", "quiet", "rapid", "river", "rustic", "sable", "scarlet",
    "silent", "silver", "solar", "steady", "stone", "swift", "tidal", "umber", "velvet", "vivid",
    "willow", "wild", "zephyr", "zinc",
];

const SYLLABLES: &[&str] = &[
    "ka", "lo", "mi", "ra", "su", "ten", "vo", "zel", "bri", "dun", "far", "gor", "hal", "jun",
    "nyx", "pol", "qui", "sar", "tov", "wex",
];

/// Names that would clash with the standard library, Cargo or common tooling.
const RESERVED: &[&str] = &[
    "alloc",
    "as",
    "break",
    "build",
    "cargo",
    "const",
    "continue",
    "core",
    "crate",
    "else",
    "enum",
    "extern",
    "false",
    "fn",
    "for",
    "if",
    "impl",
    "in",
    "let",
    "loop",
    "main",
    "match",
    "mod",
    "move",
    "mut",
    "proc_macro",
    "pub",
    "ref",
    "return",
    "self",
    "static",
    "std",
    "struct",
    "super",
    "test",
    "trait",
    "true",
    "type",
    "unsafe",
    "use",
    "where",
    "while",
];

/// Longest accepted project name (crates.io allows 64).
pub const MAX_NAME_LEN: usize = 48;

/// Words available for the first half of a name.
pub fn adjectives() -> &'static [&'static str] {
    ADJECTIVES
}

/// Pick an `(adjective, noun)` pair.
pub fn candidate<'a>(rng: &mut Rng, nouns: &'a [String]) -> Option<(&'static str, &'a str)> {
    let adjective = rng.pick(ADJECTIVES)?;
    let noun = rng.pick(nouns)?;
    Some((adjective, noun.as_str()))
}

/// Random pronounceable suffix such as `kalo` or `zelmi`.
pub fn suffix(rng: &mut Rng) -> String {
    let mut out = String::new();
    for _ in 0..2 {
        if let Some(syllable) = rng.pick(SYLLABLES) {
            out.push_str(syllable);
        }
    }
    out
}

/// Kebab-case form of a name pair.
pub fn slug(adjective: &str, noun: &str) -> String {
    format!("{adjective}-{noun}")
}

/// Title-case display form (`amber-orbit` becomes `Amber Orbit`).
pub fn title(slug: &str) -> String {
    slug.split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Convert free text into a kebab-case slug (`"My App!"` becomes `my-app`).
pub fn slugify(text: &str) -> String {
    let mapped: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    mapped
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Canonical key used to compare names: case, `-` and `_` are not significant.
pub fn canonical(name: &str) -> String {
    name.to_ascii_lowercase().replace('_', "-")
}

/// Check that `name` is a usable crate, folder and repository name.
pub fn validate(name: &str) -> Result<()> {
    let first_ok = name.chars().next().is_some_and(|c| c.is_ascii_lowercase());
    let chars_ok = name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if name.is_empty() || name.len() > MAX_NAME_LEN || !first_ok || !chars_ok {
        return Err(Error::invalid(format!(
            "'{name}' is not a valid project name (lowercase letters, digits, '-' or '_'; must start with a letter; at most {MAX_NAME_LEN} characters)"
        )));
    }
    if name.ends_with('-') || name.contains("--") {
        return Err(Error::invalid(format!(
            "'{name}' has a dangling or doubled '-'"
        )));
    }
    if RESERVED.contains(&name.replace('-', "_").as_str()) {
        return Err(Error::invalid(format!(
            "'{name}' is a reserved word or well-known crate name"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_and_slugify_round_trip() {
        assert_eq!(title("amber-orbit"), "Amber Orbit");
        assert_eq!(slugify("  My Cool_App!! "), "my-cool-app");
        assert_eq!(slugify("***"), "");
    }

    #[test]
    fn canonical_ignores_case_and_separators() {
        assert_eq!(canonical("Amber_Orbit"), canonical("amber-orbit"));
    }

    #[test]
    fn validation_rejects_bad_names() {
        for bad in [
            "",
            "1abc",
            "Abc",
            "a b",
            "std",
            "a--b",
            "trail-",
            "x".repeat(60).as_str(),
        ] {
            assert!(validate(bad).is_err(), "{bad} should be rejected");
        }
        assert!(validate("amber-orbit").is_ok());
        assert!(validate("a_b-c9").is_ok());
    }

    #[test]
    fn generated_names_are_valid() {
        let mut rng = Rng::new(5);
        let nouns = vec!["orbit".to_owned(), "ledger".to_owned()];
        for _ in 0..200 {
            let (adjective, noun) = candidate(&mut rng, &nouns).unwrap();
            validate(&slug(adjective, noun)).unwrap();
        }
        validate(&format!("amber-orbit-{}", suffix(&mut rng))).unwrap();
    }

    #[test]
    fn adjectives_are_unique_lowercase_words() {
        let mut seen = std::collections::BTreeSet::new();
        for word in adjectives() {
            assert!(word.chars().all(|c| c.is_ascii_lowercase()));
            assert!(seen.insert(*word), "duplicate adjective {word}");
        }
    }
}
