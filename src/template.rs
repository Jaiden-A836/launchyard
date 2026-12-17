//! Minimal template engine used to assemble project files from a pack.
//!
//! Two tags exist, both delimited by `@@`:
//!
//! * `@@name@@` inserts a variable and fails when it is not defined.
//! * `@@> slot@@` inserts the snippet of the component chosen for `slot`.
//!
//! The `@@` delimiter never occurs in ordinary Rust, Markdown or TOML, so template
//! files stay valid-looking source with no escaping rules.

use std::collections::BTreeMap;

use crate::error::{Error, Result};

const DELIMITER: &str = "@@";
const MAX_INCLUDE_DEPTH: usize = 4;

/// Variables and snippets available while rendering.
#[derive(Debug, Clone, Default)]
pub struct Context {
    vars: BTreeMap<String, String>,
    snippets: BTreeMap<String, String>,
}

impl Context {
    /// Create an empty context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Define or replace a variable.
    pub fn set(&mut self, key: impl Into<String>, value: impl ToString) {
        self.vars.insert(key.into(), value.to_string());
    }

    /// Define or replace the snippet inserted for `slot`.
    pub fn set_snippet(&mut self, slot: impl Into<String>, text: impl Into<String>) {
        self.snippets.insert(slot.into(), text.into());
    }

    /// Look up a variable.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.vars.get(key).map(String::as_str)
    }
}

/// One piece of a parsed template.
#[derive(Debug, PartialEq, Eq)]
enum Token<'a> {
    Text(&'a str),
    Var(&'a str),
    Include(&'a str),
}

fn tokenize(template: &str) -> Result<Vec<Token<'_>>> {
    let parts: Vec<&str> = template.split(DELIMITER).collect();
    if parts.len() % 2 == 0 {
        return Err(Error::Template(
            "unbalanced '@@' delimiter in template".into(),
        ));
    }
    let mut tokens = Vec::with_capacity(parts.len());
    for (index, part) in parts.iter().enumerate() {
        if index % 2 == 0 {
            if !part.is_empty() {
                tokens.push(Token::Text(part));
            }
            continue;
        }
        let tag = part.trim();
        if let Some(slot) = tag.strip_prefix('>') {
            tokens.push(Token::Include(slot.trim()));
        } else if tag.is_empty() {
            return Err(Error::Template("empty '@@@@' tag in template".into()));
        } else {
            tokens.push(Token::Var(tag));
        }
    }
    Ok(tokens)
}

/// Slots a template includes via `@@> slot@@`, in order of first appearance.
pub fn included_slots(template: &str) -> Result<Vec<String>> {
    let mut slots: Vec<String> = Vec::new();
    for token in tokenize(template)? {
        if let Token::Include(slot) = token {
            if !slots.iter().any(|s| s == slot) {
                slots.push(slot.to_owned());
            }
        }
    }
    Ok(slots)
}

/// Render `template` with `ctx`.
pub fn render(template: &str, ctx: &Context) -> Result<String> {
    render_at_depth(template, ctx, 0)
}

fn render_at_depth(template: &str, ctx: &Context, depth: usize) -> Result<String> {
    if depth > MAX_INCLUDE_DEPTH {
        return Err(Error::Template(
            "snippet includes are nested too deeply".into(),
        ));
    }
    let mut out = String::with_capacity(template.len());
    for token in tokenize(template)? {
        match token {
            Token::Text(text) => out.push_str(text),
            Token::Var(key) => {
                let value = ctx
                    .vars
                    .get(key)
                    .ok_or_else(|| Error::Template(format!("unknown variable '{key}'")))?;
                out.push_str(value);
            }
            Token::Include(slot) => {
                let snippet = ctx
                    .snippets
                    .get(slot)
                    .ok_or_else(|| Error::Template(format!("no snippet for slot '{slot}'")))?;
                out.push_str(&render_at_depth(snippet, ctx, depth + 1)?);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Context {
        let mut ctx = Context::new();
        ctx.set("name", "amber-orbit");
        ctx.set("n", 3);
        ctx.set_snippet("move", "step(@@n@@)");
        ctx
    }

    #[test]
    fn substitutes_variables_and_snippets() {
        let out = render("// @@name@@\nfn a() { @@> move@@ }", &ctx()).unwrap();
        assert_eq!(out, "// amber-orbit\nfn a() { step(3) }");
    }

    #[test]
    fn unknown_variable_is_an_error() {
        let err = render("@@missing@@", &ctx()).unwrap_err();
        assert!(err.to_string().contains("missing"));
    }

    #[test]
    fn unknown_slot_is_an_error() {
        assert!(render("@@> nope@@", &ctx()).is_err());
    }

    #[test]
    fn unbalanced_delimiter_is_an_error() {
        assert!(render("a @@ b", &ctx()).is_err());
        assert!(render("a @@@@ b", &ctx()).is_err());
    }

    #[test]
    fn recursive_snippets_are_cut_off() {
        let mut ctx = Context::new();
        ctx.set_snippet("loop", "@@> loop@@");
        assert!(render("@@> loop@@", &ctx).is_err());
    }

    #[test]
    fn lists_included_slots_once() {
        let slots = included_slots("@@> a@@ @@x@@ @@> b@@ @@> a@@").unwrap();
        assert_eq!(slots, vec!["a", "b"]);
    }

    #[test]
    fn plain_text_passes_through() {
        assert_eq!(
            render("no tags { } here", &Context::new()).unwrap(),
            "no tags { } here"
        );
    }
}
