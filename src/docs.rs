//! Documentation site: turns a project's README into a self-contained page.
//!
//! The page is a single `docs/index.html` with no scripts and no external
//! resources, so it can be hosted anywhere (for example GitHub Pages) or opened
//! from disk. Only the Markdown features READMEs use are supported: headings,
//! paragraphs, lists, tables, fenced code, links, bold and inline code.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Error, Result};
use crate::fsutil;

/// Where the page is written, relative to the project.
pub const SITE_FILE: &str = "docs/index.html";

/// What [`write_site`] did.
#[derive(Debug, Clone, Serialize)]
pub struct SiteReport {
    /// The page that was written or kept.
    pub page: PathBuf,
    /// Whether a new page was written.
    pub written: bool,
    /// Title taken from the README.
    pub title: String,
}

/// Build `docs/index.html` from `README.md`. An existing page is kept unless `force` is set.
pub fn write_site(dir: &Path, force: bool) -> Result<SiteReport> {
    let readme_path = dir.join("README.md");
    let markdown = std::fs::read_to_string(&readme_path).map_err(|e| Error::io(&readme_path, e))?;
    let title = first_heading(&markdown).unwrap_or_else(|| folder_name(dir));
    let page_path = dir.join(SITE_FILE);
    if page_path.exists() && !force {
        return Ok(SiteReport {
            page: page_path,
            written: false,
            title,
        });
    }
    let html = page(&title, &markdown);
    fsutil::write_text(&page_path, &html, "\n", false)?;
    Ok(SiteReport {
        page: page_path,
        written: true,
        title,
    })
}

/// The whole HTML document for a README.
pub fn page(title: &str, markdown: &str) -> String {
    let summary = first_paragraph(markdown).unwrap_or_default();
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<meta name=\"description\" content=\"{summary}\">\n<style>\n{STYLE}</style>\n</head>\n<body>\n<main>\n{body}</main>\n</body>\n</html>\n",
        title = escape(title),
        summary = escape(&summary),
        body = markdown_to_html(markdown, "../"),
    )
}

const STYLE: &str = "\
:root { color-scheme: light dark; --accent: #2563eb; }
body { margin: 0; font: 16px/1.65 system-ui, -apple-system, \"Segoe UI\", sans-serif; background: Canvas; color: CanvasText; }
main { max-width: 760px; margin: 0 auto; padding: 40px 18px 80px; }
h1 { font-size: 2.2rem; margin: 0 0 .4em; }
h2 { margin-top: 2em; padding-bottom: .2em; border-bottom: 1px solid color-mix(in srgb, currentColor 20%, transparent); }
a { color: var(--accent); }
code { font: .9em ui-monospace, Menlo, Consolas, monospace; background: color-mix(in srgb, currentColor 10%, transparent); padding: .1em .35em; border-radius: 4px; }
pre { background: color-mix(in srgb, currentColor 8%, transparent); padding: 14px; border-radius: 8px; overflow-x: auto; }
pre code { background: none; padding: 0; }
table { border-collapse: collapse; width: 100%; }
th, td { text-align: left; padding: 6px 10px; border: 1px solid color-mix(in srgb, currentColor 20%, transparent); }
";

fn folder_name(dir: &Path) -> String {
    dir.canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "Project".to_owned())
}

fn first_heading(markdown: &str) -> Option<String> {
    markdown
        .lines()
        .find_map(|line| line.strip_prefix("# "))
        .map(|text| text.trim().to_owned())
}

fn first_paragraph(markdown: &str) -> Option<String> {
    markdown
        .split("\n\n")
        .map(str::trim)
        .find(|block| !block.is_empty() && !block.starts_with('#') && !block.starts_with("```"))
        .map(|block| block.replace('\n', " "))
}

/// Escape the characters that matter in HTML text and attributes.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            ch => out.push(ch),
        }
    }
    out
}

/// Convert Markdown to an HTML fragment. Relative links get `link_base` in front,
/// because the page lives one folder below the README.
pub fn markdown_to_html(markdown: &str, link_base: &str) -> String {
    let mut out = String::new();
    let mut paragraph: Vec<&str> = Vec::new();
    let mut list: Vec<&str> = Vec::new();
    let mut table: Vec<&str> = Vec::new();
    let mut code: Option<Vec<&str>> = None;

    let flush = |out: &mut String,
                 paragraph: &mut Vec<&str>,
                 list: &mut Vec<&str>,
                 table: &mut Vec<&str>| {
        if !paragraph.is_empty() {
            out.push_str(&format!(
                "<p>{}</p>\n",
                inline(&paragraph.join(" "), link_base)
            ));
            paragraph.clear();
        }
        if !list.is_empty() {
            out.push_str("<ul>\n");
            for item in list.drain(..) {
                out.push_str(&format!("<li>{}</li>\n", inline(item, link_base)));
            }
            out.push_str("</ul>\n");
        }
        if !table.is_empty() {
            out.push_str(&render_table(table, link_base));
            table.clear();
        }
    };

    for line in markdown.lines() {
        if let Some(lines) = code.as_mut() {
            if line.trim_start().starts_with("```") {
                out.push_str(&format!(
                    "<pre><code>{}</code></pre>\n",
                    escape(&lines.join("\n"))
                ));
                code = None;
            } else {
                lines.push(line);
            }
            continue;
        }
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            flush(&mut out, &mut paragraph, &mut list, &mut table);
            code = Some(Vec::new());
        } else if trimmed.is_empty() {
            flush(&mut out, &mut paragraph, &mut list, &mut table);
        } else if let Some((level, text)) = heading(trimmed) {
            flush(&mut out, &mut paragraph, &mut list, &mut table);
            out.push_str(&format!(
                "<h{level}>{}</h{level}>\n",
                inline(text, link_base)
            ));
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            if !paragraph.is_empty() || !table.is_empty() {
                flush(&mut out, &mut paragraph, &mut list, &mut table);
            }
            list.push(item);
        } else if trimmed.starts_with('|') {
            if !paragraph.is_empty() || !list.is_empty() {
                flush(&mut out, &mut paragraph, &mut list, &mut table);
            }
            table.push(trimmed);
        } else {
            if !list.is_empty() || !table.is_empty() {
                flush(&mut out, &mut paragraph, &mut list, &mut table);
            }
            paragraph.push(trimmed);
        }
    }
    if let Some(lines) = code {
        out.push_str(&format!(
            "<pre><code>{}</code></pre>\n",
            escape(&lines.join("\n"))
        ));
    }
    flush(&mut out, &mut paragraph, &mut list, &mut table);
    out
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|c| *c == '#').count();
    let rest = line.get(level..)?;
    ((1..=4).contains(&level) && rest.starts_with(' ')).then(|| (level, rest.trim()))
}

fn split_row(row: &str) -> Vec<&str> {
    row.trim()
        .trim_matches('|')
        .split('|')
        .map(str::trim)
        .collect()
}

/// Turn the rows of a Markdown table into an HTML table, dropping the separator row.
fn render_table(rows: &[&str], link_base: &str) -> String {
    let mut out = String::from("<table>\n");
    for (index, row) in rows.iter().enumerate() {
        let cells = split_row(row);
        if cells
            .iter()
            .all(|cell| cell.chars().all(|c| matches!(c, '-' | ':' | ' ')) && !cell.is_empty())
        {
            continue;
        }
        let tag = if index == 0 { "th" } else { "td" };
        out.push_str("<tr>");
        for cell in cells {
            out.push_str(&format!("<{tag}>{}</{tag}>", inline(cell, link_base)));
        }
        out.push_str("</tr>\n");
    }
    out.push_str("</table>\n");
    out
}

/// The address a link should point to, or nothing when its scheme could run code.
fn safe_link(url: &str, link_base: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    let absolute = ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme));
    if absolute || url.starts_with('#') || url.starts_with('/') {
        Some(url.to_owned())
    } else if url.contains(':') {
        None
    } else {
        Some(format!("{link_base}{url}"))
    }
}

/// Inline Markdown: code spans, bold and links. Everything else is escaped text.
fn inline(text: &str, link_base: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        if ch == '`' {
            if let Some(end) = rest[1..].find('`') {
                out.push_str(&format!("<code>{}</code>", escape(&rest[1..=end])));
                rest = &rest[end + 2..];
                continue;
            }
        } else if let Some(after) = rest.strip_prefix("**") {
            if let Some(end) = after.find("**") {
                out.push_str(&format!(
                    "<strong>{}</strong>",
                    inline(&after[..end], link_base)
                ));
                rest = &after[end + 2..];
                continue;
            }
        } else if ch == '[' {
            if let Some((label, url, used)) = link(rest) {
                match safe_link(url, link_base) {
                    Some(href) => out.push_str(&format!(
                        "<a href=\"{}\">{}</a>",
                        escape(&href),
                        inline(label, link_base)
                    )),
                    None => out.push_str(&escape(label)),
                }
                rest = &rest[used..];
                continue;
            }
        }
        out.push_str(&escape(&ch.to_string()));
        rest = &rest[ch.len_utf8()..];
    }
    out
}

/// Parse `[label](url)` at the start of `text`; returns the label, url and bytes used.
fn link(text: &str) -> Option<(&str, &str, usize)> {
    let close = text.find("](")?;
    let label = &text[1..close];
    let after = &text[close + 2..];
    let end = after.find(')')?;
    (!label.contains('[')).then(|| (label, &after[..end], close + 2 + end + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_paragraphs_and_lists() {
        let html = markdown_to_html(
            "# Title\n\nSome *text* here.\nSecond line.\n\n- one\n- two\n",
            "",
        );
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains("<p>Some *text* here. Second line.</p>"));
        assert!(html.contains("<li>one</li>\n<li>two</li>"));
    }

    #[test]
    fn code_blocks_are_escaped_and_verbatim() {
        let html = markdown_to_html("```bash\ncargo run -- <x> && y\n```\n", "");
        assert!(html.contains("<pre><code>cargo run -- &lt;x&gt; &amp;&amp; y</code></pre>"));
    }

    #[test]
    fn tables_skip_the_separator_row() {
        let html = markdown_to_html("| A | B |\n| --- | --- |\n| 1 | `2` |\n", "");
        assert!(html.contains("<th>A</th><th>B</th>"));
        assert!(html.contains("<td>1</td><td><code>2</code></td>"));
        assert!(!html.contains("---"));
    }

    #[test]
    fn html_in_the_source_is_neutralized() {
        let html = markdown_to_html("<script>alert(1)</script> [x](javascript:alert(1))", "");
        assert!(!html.contains("<script>"));
        assert!(!html.contains("href=\"javascript"));
    }

    #[test]
    fn relative_links_are_moved_below_the_docs_folder() {
        let html = markdown_to_html(
            "See [license](LICENSE) and [site](https://example.com).",
            "../",
        );
        assert!(html.contains("href=\"../LICENSE\""));
        assert!(html.contains("href=\"https://example.com\""));
    }

    #[test]
    /// A page is written once and only replaced when forced.
    fn writes_a_page_and_keeps_an_existing_one() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("README.md"), "# Demo\n\nA demo project.\n")
            .expect("readme");
        let first = write_site(dir.path(), false).expect("written");
        assert!(first.written);
        assert_eq!(first.title, "Demo");
        let page = std::fs::read_to_string(dir.path().join(SITE_FILE)).expect("page");
        assert!(
            page.contains("<title>Demo</title>") && page.contains("content=\"A demo project.\"")
        );
        assert!(!write_site(dir.path(), false).expect("kept").written);
        assert!(write_site(dir.path(), true).expect("forced").written);
    }

    #[test]
    fn a_missing_readme_is_an_error() {
        let dir = tempfile::tempdir().expect("temp dir");
        assert!(write_site(dir.path(), false).is_err());
    }
}
