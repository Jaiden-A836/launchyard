//! Turns a [`ProjectSpec`] into the files of a project.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::thread;

use serde_json::Value;

use crate::colors;
use crate::error::{Error, Result};
use crate::fingerprint::SourceFile;
use crate::model::ProjectSpec;
use crate::pack::Pack;
use crate::process;
use crate::publish::MAX_DESCRIPTION_LEN;
use crate::template::{self, Context};

/// Build the template context for a spec: name variants, parameters, chosen
/// components (with their extra data) and the snippet of every component.
pub fn build_context(pack: &Pack, spec: &ProjectSpec) -> Context {
    let mut ctx = Context::new();
    ctx.set("slug", &spec.slug);
    ctx.set("name", &spec.slug);
    ctx.set("snake", spec.snake());
    ctx.set("upper", spec.snake().to_ascii_uppercase());
    ctx.set("title", &spec.title);
    ctx.set("description", &spec.description);
    ctx.set("genre", &spec.genre);
    ctx.set("seed", spec.seed);
    ctx.set("version", "0.1.0");
    ctx.set("edition", &spec.edition);
    ctx.set("language", &spec.language);
    set_platform(&mut ctx, spec);
    if let Some(edition) = pack
        .genres
        .get(&spec.genre)
        .and_then(|genre| genre.editions.get(&spec.edition))
    {
        ctx.set("edition.label", &edition.label);
    }

    for (name, value) in &spec.params {
        ctx.set(format!("param.{name}"), value);
    }
    for (slot, component) in &spec.components {
        ctx.set(format!("slot.{slot}.id"), &component.id);
        ctx.set(format!("slot.{slot}.name"), &component.name);
        ctx.set(format!("slot.{slot}.desc"), &component.desc);
        for (key, value) in &component.extra {
            let mut text = match value {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            if slot == "theme" {
                // Every project nudges its colours a little, so no two share exact values.
                let hue = spec.params.get("hue_shift").copied().unwrap_or(0);
                let tone = spec.params.get("tone_shift").copied().unwrap_or(0);
                if let Some(shifted) = colors::shift_hex(&text, hue, tone) {
                    text = shifted;
                }
            }
            if let Some(rgb) = hex_to_rgb(&text) {
                ctx.set(format!("slot.{slot}.{key}_rgb"), rgb);
            }
            ctx.set(format!("slot.{slot}.{key}"), text);
        }
        if let Some(snippet) = pack.snippet(&spec.genre, &spec.edition, slot, &component.id) {
            ctx.set_snippet(slot.clone(), snippet);
        }
    }
    ctx
}

/// Variables that describe which systems the project supports.
fn set_platform(ctx: &mut Context, spec: &ProjectSpec) {
    let target = spec.os_target;
    ctx.set("platform.label", target.support_label());
    ctx.set("platform.ci_runners", target.ci_runners());
    let rust_guard = target.rust_target_os().map_or_else(String::new, |os| {
        format!(
            "#[cfg(not(target_os = \"{os}\"))]\ncompile_error!(\"{} supports {} only.\");",
            spec.title,
            target.support_label().trim_end_matches(" only")
        )
    });
    ctx.set("platform.rust_guard", rust_guard);
    ctx.set(
        "platform.python_supported",
        target
            .python_platform()
            .map_or_else(|| "()".to_owned(), |name| format!("(\"{name}\",)")),
    );
    ctx.set(
        "platform.exclusive",
        if target.rust_target_os().is_some() {
            "yes"
        } else {
            "no"
        },
    );
}

/// `#RRGGBB` as `R;G;B` (decimal), the form terminals expect in colour escapes.
fn hex_to_rgb(text: &str) -> Option<String> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).ok();
    Some(format!(
        "{};{};{}",
        channel(0..2)?,
        channel(2..4)?,
        channel(4..6)?
    ))
}

/// Render the repository description for a spec and check its length.
pub fn describe(pack: &Pack, spec: &ProjectSpec) -> Result<String> {
    let genre = pack.genre(&spec.genre)?;
    let text = template::render(&genre.description, &build_context(pack, spec))?;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let length = text.chars().count();
    if length == 0 || length > MAX_DESCRIPTION_LEN {
        return Err(Error::Template(format!(
            "description of genre '{}' is {length} characters (allowed: 1-{MAX_DESCRIPTION_LEN})",
            spec.genre
        )));
    }
    Ok(text)
}

/// Render every file of the spec's genre. Rust sources are run through `rustfmt`
/// when it is installed, so the output is already in canonical style.
pub fn render_project(pack: &Pack, spec: &ProjectSpec) -> Result<Vec<SourceFile>> {
    let edition = pack.genre(&spec.genre)?.edition(&spec.edition)?;
    let ctx = build_context(pack, spec);
    let mut files = Vec::with_capacity(edition.files.len());
    for file in &edition.files {
        let source = pack
            .template(&file.template)
            .ok_or_else(|| Error::Pack(format!("missing template '{}'", file.template)))?;
        let mut content = template::render(source, &ctx)
            .map_err(|e| Error::Template(format!("{}: {e}", file.template)))?;
        let output = template::render(&file.output, &ctx)
            .map_err(|e| Error::Template(format!("{}: {e}", file.output)))?;
        if output.ends_with(".rs") {
            if let Some(formatted) = format_rust(&content) {
                content = formatted;
            }
        }
        files.push(SourceFile {
            path: output,
            content,
        });
    }
    Ok(files)
}

/// Format Rust source with `rustfmt`; `None` when it is unavailable or rejects the input.
pub fn format_rust(source: &str) -> Option<String> {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    if !*AVAILABLE.get_or_init(|| process::is_available("rustfmt")) {
        return None;
    }
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2021", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let input = source.to_owned();
    // Feed stdin from a thread so a full pipe cannot deadlock the read of stdout.
    let writer = thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child.wait_with_output().ok()?;
    writer.join().ok()?.ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colours_become_rgb_triplets() {
        assert_eq!(hex_to_rgb("#FFB000").as_deref(), Some("255;176;0"));
        assert_eq!(hex_to_rgb("FFB000"), None);
        assert_eq!(hex_to_rgb("#FFB0"), None);
        assert_eq!(hex_to_rgb("#GGGGGG"), None);
    }

    #[test]
    fn formatter_normalizes_source_or_is_absent() {
        match format_rust("fn  main( ){ }") {
            Some(text) => assert_eq!(text.trim(), "fn main() {}"),
            None => assert!(!process::is_available("rustfmt")),
        }
    }

    #[test]
    fn formatter_rejects_invalid_source() {
        assert!(format_rust("fn (((").is_none());
    }
}
