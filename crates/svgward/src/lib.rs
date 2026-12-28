//! svgward: check or sanitise SVG files by an allowlist: no scripts, handlers, external fetches, entities or editor
//! metadata.
//!
//! Allowlist, not denylist: an element, attribute or namespace that is not listed is a finding and `fix` drops it.
//! Links (href, xlink:href, url(...)) may point only inside the file (`#id`); `<a>` may also link to http(s) or
//! mailto, `<image>` may embed a data: PNG, JPEG, GIF or WebP. CSS may not @import, load url()s outside the file, or
//! declare @font-face. A DOCTYPE with entities (XXE, billion laughs), a file or a `<use>` expansion over [`USE_LIMIT`]
//! elements, nested patterns, masks, clip paths and markers over [`PAINT_LIMIT`], a root width or height over
//! [`SIZE_LIMIT`] px, nesting over [`DEPTH_LIMIT`] or a file that does not parse is refused. The limits are estimates
//! from the file alone; `docs/policy.md` says what they leave out.
//!
//! A page that inlines a file reads it with the HTML parser. The differences between the two parsers that are known
//! (`docs/policy.md`) are findings, and `crates/svgward/tests/inline.rs` compares both readings of generated files:
//! elements, attributes and text. A line break between two parts of a value may stay, where a space means the same.
//!
//! The behaviour spec is `tests/golden.json`: findings, statuses and output for every corpus entry
//! (`crates/svgward/tests/golden.rs`). The crate makes no network call.

#[cfg(feature = "cli")]
mod config;
mod css;
mod expand;
mod motion;
mod profile;
mod pyrepr;
mod raw;
mod rules;
mod size;
mod theme;
mod tree;

use std::collections::HashSet;
use std::fmt;

#[cfg(feature = "cli")]
pub use config::{Config, FILE_NAME as CONFIG_FILE, Rule};
pub use profile::{DURATIONS_MS, Options, Profile, check_profile};
pub use pyrepr::{list_repr, str_repr};
pub use theme::{ThemeMode, ThemeResult, recolour};
pub use tree::DEPTH_LIMIT;

use rules::{SVG, XLINK};
use tree::{Element, Node, Parsed};

/// Elements after expanding every `<use>`.
pub const USE_LIMIT: usize = 10_000;
/// Elements drawn once patterns, masks, clip paths and markers are counted for every element that names them.
pub const PAINT_LIMIT: usize = 1_000_000;
/// Width or height in px, the common canvas maximum.
pub const SIZE_LIMIT: f64 = 16_384.0;

/// Input that cannot be made safe by dropping parts: it is left unchanged. The text is the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

fn parse(text: &str) -> Result<Parsed, Refused> {
    if rules::has_entity(text) {
        return Err(Refused("entity declaration (XXE or entity expansion)".to_owned()));
    }
    let parsed = tree::parse(text)?;
    let root = &parsed.root;
    if root.ns != SVG || root.local != "svg" {
        return Err(Refused(format!("root is {}, not an SVG <svg>", root.clark())));
    }
    Ok(parsed)
}

/// Why a `<style>` element is unsafe. Its sheet is all its own text, so it may hold no element: removing one later
/// would also remove the text after it and change the sheet that was checked.
fn style_problem(style: &Element) -> Option<String> {
    if style.children.iter().any(|c| matches!(c, Node::Element(_))) {
        return Some("has a child element".to_owned());
    }
    rules::css_problem(&style.own_text())
}

/// `allow_script` keeps a `<script>` element (its attributes are still checked); only a profile check asks for it,
/// never [`sanitize`].
fn walk(parent: &mut Element, findings: &mut Vec<String>, allow_script: bool) {
    // HTML reads the children of an SVG <title> or <desc> as HTML elements, with other rules for their content.
    let text_only = matches!(parent.local.as_str(), "title" | "desc").then(|| parent.local.clone());
    let in_style = parent.local == "style";
    let parent_prefix = parent.prefix.clone(); // that one is a finding already
    let mut i = 0;
    while i < parent.children.len() {
        let child = match &mut parent.children[i] {
            Node::Element(child) => child,
            Node::Comment(comment) => {
                if let Some(problem) = rules::comment_problem(comment, in_style) {
                    findings.push(problem);
                    parent.children.remove(i); // the text after it stays
                } else {
                    i += 1;
                }
                continue;
            }
            Node::Text(_) => {
                i += 1;
                continue;
            }
        };
        let local = child.local.clone();
        let kept_script = allow_script && child.ns == SVG && local == "script";
        let mut problem = if kept_script { None } else { rules::element_problem(&child.ns, &local) };
        if problem.is_none()
            && let Some(text_only) = &text_only
        {
            problem = Some(format!("<{text_only}> has a child element <{local}>"));
        }
        if problem.is_none() && local == "style" {
            problem = style_problem(child).map(|p| format!("<style> {p}"));
        }
        if problem.is_none() && (local == "animate" || local == "set") {
            let name = child.get("attributeName").unwrap_or_default();
            problem = rules::attr_problem(&local, "", "attributeName", name).map(|p| format!("<{local}> {p}"));
        }
        if let Some(problem) = problem {
            findings.push(problem);
            parent.remove_child(i);
            continue;
        }
        if !child.prefix.is_empty() && child.prefix != parent_prefix {
            findings.push(format!("prefix on <{}:{local}>", rules::head(&child.prefix, 40)));
        }
        check_attrs(child, findings);
        walk(child, findings, allow_script);
        i += 1;
    }
}

/// Both readings of a value must be safe. A value or a name that the two parsers only read differently stays: `fix`
/// writes it as XML read it, in a form HTML reads the same.
fn check_attrs(e: &mut Element, findings: &mut Vec<String>) {
    let tag = e.local.clone();
    let mut names = HashSet::new();
    e.attrs.retain(|a| {
        let unsafe_value = |value: &str| rules::attr_problem(&tag, &a.ns, &a.local, value);
        let html = a.html.as_deref();
        if let Some(problem) = unsafe_value(&a.value).or_else(|| html.and_then(unsafe_value)) {
            findings.push(format!("<{tag}> {problem}"));
            return false;
        }
        if !names.insert((a.ns.clone(), a.local.to_lowercase())) {
            findings.push(format!("<{tag}> attribute {} differs from another only in case", a.local));
            return false;
        }
        if a.ns == XLINK && a.prefix != "xlink" {
            findings.push(format!("<{tag}> XLink prefix {}:{}", rules::head(&a.prefix, 40), a.local));
        }
        if let Some(problem) = html.and_then(|html| rules::reading_problem(&a.ns, &a.local, html)) {
            findings.push(format!("<{tag}> {problem}"));
        }
        true
    });
}

/// The checks read UTF-8, but a browser decodes by the XML declaration, so any other declared encoding is refused:
/// the two readings could differ.
fn declared_encoding(text: &str) -> Result<(), Refused> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = body.strip_prefix("<?xml").filter(|rest| rest.starts_with(char::is_whitespace)) else {
        return Ok(());
    };
    let declaration = rest.split("?>").next().unwrap_or(rest);
    let Some((_, after)) = declaration.split_once("encoding") else {
        return Ok(());
    };
    let value = after.trim_start().strip_prefix('=').map_or("", str::trim_start);
    let name = ['"', '\''].into_iter().find_map(|quote| value.strip_prefix(quote)?.split(quote).next());
    match name {
        Some(name) if name.eq_ignore_ascii_case("utf-8") => Ok(()),
        Some(name) if name.eq_ignore_ascii_case("us-ascii") && text.is_ascii() => Ok(()),
        _ => {
            Err(Refused(format!("declared encoding is not UTF-8 ({})", rules::head(name.unwrap_or("unreadable"), 40))))
        }
    }
}

fn inspect_tree(text: &str) -> Result<(Vec<String>, Element), Refused> {
    inspect_tree_allowing(text, false)
}

fn inspect_tree_allowing(text: &str, allow_script: bool) -> Result<(Vec<String>, Element), Refused> {
    declared_encoding(text)?;
    let references = raw::remapped_references(text)?;
    let Parsed { mut root, outer_comments } = parse(text)?;
    let mut findings = Vec::new();
    if let Some(declaration) = rules::malformed_declaration(text) {
        findings.push(format!("malformed XML declaration {}", rules::head(declaration, 60)));
    }
    if rules::has_doctype(text) {
        findings.push("doctype".to_owned());
    }
    for pi in rules::processing_instructions(text) {
        findings.push(format!("processing instruction {}", rules::head(pi, 60)));
    }
    findings.extend(outer_comments.iter().filter_map(|comment| rules::comment_problem(comment, false)));
    findings.extend(references);
    if !root.prefix.is_empty() {
        findings.push(format!("prefix on the root <{}:svg>", rules::head(&root.prefix, 40)));
    }
    if size::largest(&root) > SIZE_LIMIT {
        let (width, height) = (root.get("width"), root.get("height"));
        let show = |v: Option<&str>| v.unwrap_or("None").to_owned();
        return Err(Refused(format!("size over {SIZE_LIMIT} px ({} x {})", show(width), show(height))));
    }
    expand::check(&root)?;
    check_attrs(&mut root, &mut findings);
    walk(&mut root, &mut findings, allow_script);
    Ok((findings, root))
}

/// Every finding in one SVG text, in document order.
///
/// # Errors
/// [`Refused`] for what dropping parts cannot fix: a declared encoding other than UTF-8, entities, a `<use>` bomb, an oversize canvas, deep nesting, bad XML.
pub fn inspect(text: &str) -> Result<Vec<String>, Refused> {
    inspect_tree(text).map(|(findings, _)| findings)
}

/// The cleaned SVG text and what was removed.
///
/// # Errors
/// [`Refused`], as [`inspect`], and when what is left would be refused or have a finding: the result always passes.
pub fn sanitize(text: &str) -> Result<(String, Vec<String>), Refused> {
    let (findings, root) = inspect_tree(text)?;
    let mut body = tree::serialize(&root);
    if text.ends_with('\n') {
        body.push('\n');
    }
    if !findings.is_empty() {
        recheck(&body)?;
    }
    Ok((body, findings))
}

/// Refuse what `fix` made when it does not pass: dropping a part can bring another to life, such as the next element
/// with an id or the link behind a link.
fn recheck(body: &str) -> Result<(), Refused> {
    let left = inspect(body).map_err(|err| Refused(format!("still refused after the fix: {err}")))?;
    if left.is_empty() {
        Ok(())
    } else {
        Err(Refused(format!("still has findings after the fix: {}", list_repr(&left))))
    }
}

#[cfg(test)]
mod tests {
    use super::recheck;

    #[test]
    fn a_result_that_does_not_pass_is_refused() {
        let svg = |inside: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{inside}</svg>");
        assert!(recheck(&svg("<path/>")).is_ok());
        assert!(recheck(&svg("<script/>")).is_err());
        assert!(recheck("<svg").is_err());
    }
}
