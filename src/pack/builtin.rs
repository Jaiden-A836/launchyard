//! Templates and catalog bundled into the binary.

/// Contents of `packs/default/pack.json`.
pub(super) const MANIFEST: &str = include_str!("../../packs/default/pack.json");

// Every file under `packs/default/templates`, keyed by its path inside that folder.
// The list is written by `build.rs`, so new templates are picked up automatically.
include!(concat!(env!("OUT_DIR"), "/templates.rs"));
