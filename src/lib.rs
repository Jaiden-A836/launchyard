//! launchyard mass-produces small, distinct, commercial-ready Rust projects and
//! provides the release tooling behind them as a library.
//!
//! # Two ways to use it
//!
//! **As a factory.** Pick a genre, and [`Factory`] writes projects that each have a
//! unique name and unique code, with README, LICENSE, CI workflow, launch scripts
//! and tests included. Everything it knows lives in a [`Pack`], so new genres and
//! components are data, not code.
//!
//! **As a toolbox.** The release steps work on any project and can be used on
//! their own: [`scaffold::ensure_essentials`], [`diagnostics::audit`],
//! [`bridge::add_desktop_shell`], [`publish::publish`], [`launchers::emit`] and
//! [`license::mit`].
//!
//! # Example
//!
//! ```
//! use launchyard::{Factory, GenerateOptions, Pack, Registry};
//!
//! # fn main() -> launchyard::Result<()> {
//! let out = std::env::temp_dir().join(format!("launchyard-doc-{}", std::process::id()));
//! let pack = Pack::builtin()?;
//! let mut registry = Registry::in_memory();
//!
//! let mut options = GenerateOptions::new("utility", &out);
//! options.count = 2;
//! let projects = Factory::new(&pack, &mut registry).generate(&options)?;
//!
//! assert_eq!(projects.len(), 2);
//! assert_ne!(projects[0].spec.slug, projects[1].spec.slug);
//! assert_ne!(projects[0].fingerprint, projects[1].fingerprint);
//! # std::fs::remove_dir_all(&out).ok();
//! # Ok(())
//! # }
//! ```

pub mod bridge;
#[cfg(feature = "cli")]
pub mod cli;
pub mod colors;
pub mod diagnostics;
pub mod docs;
pub mod error;
pub mod factory;
pub mod fingerprint;
pub mod fsutil;
pub mod launchers;
pub mod license;
pub mod model;
pub mod names;
pub mod pack;
pub mod process;
pub mod publish;
pub mod queue;
pub mod registry;
pub mod render;
pub mod rng;
pub mod scaffold;
pub mod template;
pub mod verify;

pub use error::{Error, Result};
pub use factory::{Factory, GenerateOptions, GeneratedProject, ProjectManifest};
pub use model::{CommandResult, ExitCode, OsTarget, ProjectSpec};
pub use pack::Pack;
pub use registry::Registry;
