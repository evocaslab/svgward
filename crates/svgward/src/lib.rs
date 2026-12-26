//! svgward: check or sanitise SVG files by an allowlist: no scripts, handlers, external fetches, entities or editor
//! metadata.
//!
//! Allowlist, not denylist: an element, attribute or namespace that is not listed is a finding and `fix` drops it.
//! Links (href, xlink:href, url(...)) may point only inside the file (`#id`); `<a>` may also link to http(s) or
//! mailto, `<image>` may embed a data: PNG, JPEG, GIF or WebP. CSS may not @import, load url()s outside the file, or
//! declare @font-face. A DOCTYPE with entities (XXE, billion laughs), a `<use>` expansion over [`USE_LIMIT`], nested
//! patterns, masks, clip paths and markers over [`PAINT_LIMIT`], a size over [`SIZE_LIMIT`] px, nesting over
//! [`DEPTH_LIMIT`] or a file that does not parse is refused.
//!
//! A clean file gives the same elements and style sheets when a page inlines it, where the HTML parser reads it
//! (`crates/svgward/tests/inline.rs`): what the two parsers read differently is a finding.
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
mod rules;
mod theme;
mod tree;

use std::fmt;

#[cfg(feature = "cli")]
pub use config::{Config, FILE_NAME as CONFIG_FILE, Rule};
pub use profile::{DURATIONS_MS, Options, Profile, check_profile};
pub use pyrepr::{list_repr, str_repr};
pub use theme::{ThemeMode, ThemeResult, recolour};
pub use tree::DEPTH_LIMIT;

use rules::SVG;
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
        check_attrs(child, findings);
        walk(child, findings, allow_script);
        i += 1;
    }
}

fn check_attrs(e: &mut Element, findings: &mut Vec<String>) {
    let tag = e.local.clone();
    e.attrs.retain(|a| {
        rules::attr_problem(&tag, &a.ns, &a.local, &a.value).is_none_or(|problem| {
            findings.push(format!("<{tag}> {problem}"));
            false
        })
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
    let Parsed { mut root, outer_comments, prefix } = parse(text)?;
    let mut findings = Vec::new();
    if rules::has_doctype(text) {
        findings.push("doctype".to_owned());
    }
    for pi in rules::processing_instructions(text) {
        findings.push(format!("processing instruction {}", rules::head(pi, 60)));
    }
    findings.extend(outer_comments.iter().filter_map(|comment| rules::comment_problem(comment, false)));
    if let Some(prefix) = prefix {
        findings.push(format!("prefix on the root <{}:svg>", rules::head(&prefix, 40)));
    }
    let (width, height) = (root.get("width"), root.get("height"));
    let styled = rules::style_size_px(root.get("style").unwrap_or_default());
    if rules::size_px(width).max(rules::size_px(height)).max(styled) > SIZE_LIMIT {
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
/// [`Refused`], as [`inspect`].
pub fn sanitize(text: &str) -> Result<(String, Vec<String>), Refused> {
    let (findings, root) = inspect_tree(text)?;
    let mut body = tree::serialize(&root);
    if text.ends_with('\n') {
        body.push('\n');
    }
    Ok((body, findings))
}
