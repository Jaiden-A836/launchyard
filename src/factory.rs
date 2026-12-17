//! The batch factory: picks components, names and tunables, renders the files and
//! records every project in the [`Registry`] so none repeats.
//!
//! Uniqueness works on three levels:
//!
//! 1. **Name**: a project name is never reused, whatever its case or separators,
//!    and never collides with an existing folder in the output directory.
//! 2. **Combination**: the factory first looks for a component combination that has
//!    not been produced yet, and only repeats one when all are used up.
//! 3. **Code**: the normalized content fingerprint must be new. Numeric tunables
//!    make repeated combinations differ, and a collision triggers a new roll.
//!
//! The same seed with the same registry state always yields the same projects.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::bridge;
use crate::error::{Error, Result};
use crate::fingerprint::{self, SourceFile};
use crate::fsutil;
use crate::model::{Component, OsTarget, ProjectSpec};
use crate::names;
use crate::pack::{Genre, Pack};
use crate::registry::{Entry, Registry};
use crate::render;
use crate::rng::Rng;
use crate::scaffold::{self, ScaffoldOptions};

/// File written into every generated project, describing how it was made.
pub const MANIFEST_FILE: &str = "launchyard.json";

/// Largest batch accepted in one call.
pub const MAX_BATCH: usize = 500;

const MAX_ATTEMPTS: usize = 64;
const FRESH_COMBINATION_ATTEMPTS: usize = 32;
const NAME_TRIES: usize = 48;

/// Parameters of one batch.
#[derive(Debug, Clone)]
pub struct GenerateOptions {
    /// Genre key from the pack.
    pub genre: String,
    /// Number of projects to create (1 to [`MAX_BATCH`]).
    pub count: usize,
    /// Seed for all random choices.
    pub seed: u64,
    /// Launch scripts to create.
    pub os_target: OsTarget,
    /// Folder the projects are created in.
    pub out_dir: PathBuf,
    /// Copyright holder for the LICENSE file.
    pub author: Option<String>,
    /// Also write `examples/desktop_shell.rs`.
    pub desktop_shell: bool,
}

impl GenerateOptions {
    /// Options for one project of `genre` in `out_dir`, with default seed 42.
    pub fn new(genre: impl Into<String>, out_dir: impl Into<PathBuf>) -> Self {
        Self {
            genre: genre.into(),
            count: 1,
            seed: 42,
            os_target: OsTarget::All,
            out_dir: out_dir.into(),
            author: None,
            desktop_shell: false,
        }
    }
}

/// Record stored in `launchyard.json` of every generated project.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectManifest {
    /// launchyard version that produced the project.
    pub launchyard_version: String,
    /// Pack name.
    pub pack: String,
    /// Pack version.
    pub pack_version: String,
    /// Everything that was chosen.
    pub spec: ProjectSpec,
    /// Normalized content fingerprint of [`ProjectManifest::files`].
    pub fingerprint: String,
    /// Files covered by the fingerprint.
    pub files: Vec<String>,
}

/// One project written to disk.
#[derive(Debug, Clone, Serialize)]
pub struct GeneratedProject {
    /// Project folder.
    pub path: PathBuf,
    /// What was chosen.
    pub spec: ProjectSpec,
    /// Content fingerprint.
    pub fingerprint: String,
    /// Files created from templates.
    pub files: Vec<String>,
    /// Release files added around them (LICENSE, CI, launchers, ...).
    pub scaffolded: Vec<String>,
}

/// Produces projects from a [`Pack`], consulting and updating a [`Registry`].
pub struct Factory<'a> {
    pack: &'a Pack,
    registry: &'a mut Registry,
}

impl<'a> Factory<'a> {
    /// Create a factory over a pack and registry.
    pub fn new(pack: &'a Pack, registry: &'a mut Registry) -> Self {
        Self { pack, registry }
    }

    /// Generate `options.count` unique projects. The registry is saved after each one.
    pub fn generate(&mut self, options: &GenerateOptions) -> Result<Vec<GeneratedProject>> {
        if options.count == 0 || options.count > MAX_BATCH {
            return Err(Error::invalid(format!(
                "count must be between 1 and {MAX_BATCH}"
            )));
        }
        let genre = self.pack.genre(&options.genre)?;
        fs::create_dir_all(&options.out_dir).map_err(|e| Error::io(&options.out_dir, e))?;

        let mut produced = Vec::with_capacity(options.count);
        for index in 1..=options.count as u64 {
            let mut rng = Rng::from_parts(options.seed, index);
            produced.push(self.generate_one(genre, options, &mut rng)?);
        }
        Ok(produced)
    }

    fn generate_one(
        &mut self,
        genre: &Genre,
        options: &GenerateOptions,
        rng: &mut Rng,
    ) -> Result<GeneratedProject> {
        for attempt in 0..MAX_ATTEMPTS {
            let slug = self.unique_slug(rng, genre, &options.out_dir)?;
            let mut spec = ProjectSpec {
                title: names::title(&slug),
                slug,
                genre: options.genre.clone(),
                seed: rng.below(1_000_000_000),
                os_target: options.os_target,
                language: self.pack.language.clone(),
                components: roll_components(genre, rng),
                params: roll_params(genre, rng),
                description: String::new(),
            };
            // Look for an unseen combination first; repeat one only when none is left.
            if attempt < FRESH_COMBINATION_ATTEMPTS
                && self.registry.has_signature(&spec.signature())
            {
                continue;
            }
            spec.description = render::describe(self.pack, &spec)?;
            let files = render::render_project(self.pack, &spec)?;
            let fingerprint = fingerprint::fingerprint(&files, &spec.slug, &spec.title);
            if self.registry.has_fingerprint(&fingerprint) {
                continue;
            }
            return self.write_project(options, spec, files, fingerprint);
        }
        Err(Error::Exhausted(format!(
            "no new '{}' project after {MAX_ATTEMPTS} attempts; extend the pack with more components or parameters",
            options.genre
        )))
    }

    /// A name that is neither registered nor an existing folder.
    fn unique_slug(&self, rng: &mut Rng, genre: &Genre, out_dir: &Path) -> Result<String> {
        let taken = |slug: &str| self.registry.has_name(slug) || out_dir.join(slug).exists();
        for _ in 0..NAME_TRIES {
            let (adjective, noun) = names::candidate(rng, &genre.nouns)
                .ok_or_else(|| Error::Pack("genre has no nouns".into()))?;
            let slug = names::slug(adjective, noun);
            if !taken(&slug) {
                return Ok(slug);
            }
        }
        for _ in 0..NAME_TRIES {
            let (adjective, noun) = names::candidate(rng, &genre.nouns)
                .ok_or_else(|| Error::Pack("genre has no nouns".into()))?;
            let slug = format!("{}-{}", names::slug(adjective, noun), names::suffix(rng));
            if !taken(&slug) {
                return Ok(slug);
            }
        }
        Err(Error::Exhausted("every candidate name is taken".into()))
    }

    fn write_project(
        &mut self,
        options: &GenerateOptions,
        spec: ProjectSpec,
        files: Vec<SourceFile>,
        fingerprint: String,
    ) -> Result<GeneratedProject> {
        let dir = options.out_dir.join(&spec.slug);
        let outcome = self.write_files(options, &spec, &files, &fingerprint, &dir);
        let scaffolded = match outcome {
            Ok(scaffolded) => scaffolded,
            Err(error) => {
                // The folder did not exist before this attempt, so removing it is safe.
                fs::remove_dir_all(&dir).ok();
                return Err(error);
            }
        };
        self.registry.insert(Entry {
            name: spec.slug.clone(),
            genre: spec.genre.clone(),
            signature: spec.signature(),
            fingerprint: fingerprint.clone(),
            seed: spec.seed,
            path: dir.to_string_lossy().into_owned(),
            created_at: fsutil::unix_seconds(),
        })?;
        self.registry.save()?;
        Ok(GeneratedProject {
            path: dir,
            fingerprint,
            files: files.into_iter().map(|f| f.path).collect(),
            scaffolded,
            spec,
        })
    }

    fn write_files(
        &self,
        options: &GenerateOptions,
        spec: &ProjectSpec,
        files: &[SourceFile],
        fingerprint: &str,
        dir: &Path,
    ) -> Result<Vec<String>> {
        let newline = options.os_target.newline();
        for file in files {
            fsutil::write_text(&dir.join(&file.path), &file.content, newline, false)?;
        }
        let manifest = ProjectManifest {
            launchyard_version: env!("CARGO_PKG_VERSION").to_owned(),
            pack: self.pack.name.clone(),
            pack_version: self.pack.version.clone(),
            spec: spec.clone(),
            fingerprint: fingerprint.to_owned(),
            files: files.iter().map(|f| f.path.clone()).collect(),
        };
        let mut json = serde_json::to_string_pretty(&manifest)?;
        json.push('\n');
        fsutil::write_text(&dir.join(MANIFEST_FILE), &json, newline, false)?;

        let report = scaffold::ensure_essentials(
            dir,
            &ScaffoldOptions {
                name: spec.slug.clone(),
                description: spec.description.clone(),
                author: options.author.clone(),
                os_target: options.os_target,
            },
        )?;
        let mut scaffolded = report.created;
        if options.desktop_shell {
            let shell = bridge::add_desktop_shell(dir, Some(&spec.slug))?;
            scaffolded.push(
                shell
                    .shell
                    .strip_prefix(dir)
                    .unwrap_or(&shell.shell)
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        scaffolded.push(MANIFEST_FILE.to_owned());
        Ok(scaffolded)
    }
}

fn roll_components(genre: &Genre, rng: &mut Rng) -> BTreeMap<String, Component> {
    genre
        .slots
        .iter()
        .filter_map(|(slot, options)| {
            let pick = rng.pick(options)?;
            Some((
                slot.clone(),
                Component {
                    slot: slot.clone(),
                    id: pick.id.clone(),
                    name: pick.name.clone(),
                    desc: pick.desc.clone(),
                    extra: pick.extra.clone(),
                },
            ))
        })
        .collect()
}

fn roll_params(genre: &Genre, rng: &mut Rng) -> BTreeMap<String, i64> {
    genre
        .params
        .iter()
        .map(|(name, range)| (name.clone(), rng.range(range.min, range.max)))
        .collect()
}

/// Read the manifest of a generated project.
pub fn read_manifest(project_dir: &Path) -> Result<ProjectManifest> {
    let path = project_dir.join(MANIFEST_FILE);
    let text = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
    serde_json::from_str(&text).map_err(|e| Error::invalid(format!("{}: {e}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn batch(
        genre: &str,
        count: usize,
        seed: u64,
        dir: &Path,
        registry: &mut Registry,
    ) -> Vec<GeneratedProject> {
        let pack = Pack::builtin().unwrap();
        let mut options = GenerateOptions::new(genre, dir);
        options.count = count;
        options.seed = seed;
        options.author = Some("Test Author".into());
        Factory::new(&pack, registry).generate(&options).unwrap()
    }

    #[test]
    fn every_genre_produces_unique_names_and_code() {
        for genre in ["arcade", "productivity", "utility"] {
            let dir = tempfile::tempdir().unwrap();
            let mut registry = Registry::in_memory();
            let projects = batch(genre, 25, 7, dir.path(), &mut registry);
            let names: BTreeSet<_> = projects.iter().map(|p| p.spec.slug.clone()).collect();
            let prints: BTreeSet<_> = projects.iter().map(|p| p.fingerprint.clone()).collect();
            assert_eq!(names.len(), 25, "{genre}: duplicate names");
            assert_eq!(prints.len(), 25, "{genre}: duplicate code");
            assert_eq!(registry.len(), 25);
        }
    }

    #[test]
    fn same_seed_and_registry_state_is_deterministic() {
        let (a_dir, b_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let a = batch("arcade", 5, 99, a_dir.path(), &mut Registry::in_memory());
        let b = batch("arcade", 5, 99, b_dir.path(), &mut Registry::in_memory());
        let key = |p: &GeneratedProject| (p.spec.slug.clone(), p.fingerprint.clone());
        assert_eq!(
            a.iter().map(key).collect::<Vec<_>>(),
            b.iter().map(key).collect::<Vec<_>>()
        );
    }

    #[test]
    fn repeating_a_run_never_repeats_a_name_or_code() {
        let dir = tempfile::tempdir().unwrap();
        let mut registry = Registry::in_memory();
        let first = batch("utility", 10, 5, dir.path(), &mut registry);
        let second = batch("utility", 10, 5, dir.path(), &mut registry);
        let all: Vec<_> = first.iter().chain(&second).collect();
        let names: BTreeSet<_> = all.iter().map(|p| p.spec.slug.as_str()).collect();
        let prints: BTreeSet<_> = all.iter().map(|p| p.fingerprint.as_str()).collect();
        assert_eq!((names.len(), prints.len()), (20, 20));
    }

    #[test]
    fn exhausting_all_combinations_still_yields_distinct_projects() {
        // "productivity" has 3*3*3*2 = 54 combinations; 70 projects must reuse some.
        let dir = tempfile::tempdir().unwrap();
        let mut registry = Registry::in_memory();
        let projects = batch("productivity", 70, 1, dir.path(), &mut registry);
        let prints: BTreeSet<_> = projects.iter().map(|p| p.fingerprint.as_str()).collect();
        assert_eq!(prints.len(), 70);
    }

    #[test]
    fn project_layout_and_manifest_are_complete() {
        let dir = tempfile::tempdir().unwrap();
        let projects = batch("arcade", 1, 3, dir.path(), &mut Registry::in_memory());
        let project = &projects[0];
        for file in [
            "Cargo.toml",
            "src/main.rs",
            "src/lib.rs",
            "README.md",
            "LICENSE",
            ".gitignore",
            "CHANGELOG.md",
            ".github/workflows/ci.yml",
            "run.sh",
            "run.bat",
            MANIFEST_FILE,
        ] {
            assert!(project.path.join(file).is_file(), "{file} missing");
        }
        let manifest = read_manifest(&project.path).unwrap();
        assert_eq!(manifest.fingerprint, project.fingerprint);
        assert!(project.spec.description.chars().count() <= crate::publish::MAX_DESCRIPTION_LEN);
        let license = fs::read_to_string(project.path.join("LICENSE")).unwrap();
        assert!(license.contains("Test Author"));
    }

    #[test]
    fn bad_requests_are_rejected() {
        let pack = Pack::builtin().unwrap();
        let mut registry = Registry::in_memory();
        let dir = tempfile::tempdir().unwrap();
        let mut options = GenerateOptions::new("nonexistent", dir.path());
        assert!(Factory::new(&pack, &mut registry)
            .generate(&options)
            .is_err());
        options.genre = "arcade".into();
        options.count = 0;
        assert!(Factory::new(&pack, &mut registry)
            .generate(&options)
            .is_err());
        options.count = MAX_BATCH + 1;
        assert!(Factory::new(&pack, &mut registry)
            .generate(&options)
            .is_err());
    }

    #[test]
    fn reserved_names_are_never_used() {
        let dir = tempfile::tempdir().unwrap();
        let mut registry = Registry::in_memory();
        let probe = batch("utility", 1, 11, dir.path(), &mut Registry::in_memory());
        let name = probe[0].spec.slug.clone();
        registry.reserve(&name).unwrap();
        let out = tempfile::tempdir().unwrap();
        let projects = batch("utility", 1, 11, out.path(), &mut registry);
        assert_ne!(projects[0].spec.slug, name);
    }
}
