//! Generate a batch of unique projects with a registry stored on disk.
//!
//! Run with `cargo run --example generate_batch -- <output-folder>`. Running it
//! again with the same folder produces new names and new code every time.

use std::path::PathBuf;

use launchyard::{Factory, GenerateOptions, Pack, Registry};

fn main() -> launchyard::Result<()> {
    let out: PathBuf = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("launchyard-example-output"));

    let pack = Pack::builtin()?;
    let mut registry = Registry::open(&Registry::default_path(&out))?;

    let mut options = GenerateOptions::new("productivity", &out);
    options.count = 3;
    options.author = Some("Example Author".to_owned());

    for project in Factory::new(&pack, &mut registry).generate(&options)? {
        println!("{}  {}", project.spec.slug, project.path.display());
    }
    Ok(())
}
