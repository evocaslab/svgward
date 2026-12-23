//! svgward: check or sanitise SVG files by an allowlist: no scripts, handlers, external fetches, entities or editor
//! metadata.
//!
//! Allowlist, not denylist: an element, attribute or namespace that is not listed is a finding and `fix` drops it.
//! Links (href, xlink:href, url(...)) may point only inside the file (`#id`); `<a>` may also link to http(s) or
//! mailto, `<image>` may embed a data: PNG, JPEG, GIF or WebP. CSS may not @import, load url()s outside the file, or
//! declare @font-face. A DOCTYPE with entities (XXE, billion laughs), a `<use>` expansion over [`USE_LIMIT`], a size
//! over [`SIZE_LIMIT`] px, nesting over [`DEPTH_LIMIT`] or a file that does not parse is refused.
//!
//! The behaviour spec is `tests/golden.json`: findings, statuses and output for every corpus entry
//! (`crates/svgward/tests/golden.rs`). The crate makes no network call.

#[cfg(feature = "cli")]
mod config;
mod css;
mod motion;
mod profile;
mod pyrepr;
mod rules;
mod theme;
mod tree;

use std::collections::{HashMap, HashSet};
use std::fmt;

#[cfg(feature = "cli")]
pub use config::{Config, FILE_NAME as CONFIG_FILE, Rule};
pub use profile::{DURATIONS_MS, Options, Profile, check_profile};
pub use pyrepr::{list_repr, str_repr};
pub use theme::{ThemeMode, ThemeResult, recolour};
pub use tree::DEPTH_LIMIT;

use rules::{SVG, XLINK};
use tree::{Element, Node};

/// Elements after expanding every `<use>`.
pub const USE_LIMIT: usize = 10_000;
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

fn parse(text: &str) -> Result<Element, Refused> {
    if rules::has_entity(text) {
        return Err(Refused("entity declaration (XXE or entity expansion)".to_owned()));
    }
    let root = tree::parse(text)?;
    if root.ns != SVG || root.local != "svg" {
        return Err(Refused(format!("root is {}, not an SVG <svg>", root.clark())));
    }
    Ok(root)
}

/// Element count after expanding every `<use>`; a cycle counts as over the limit. The same walk, memo and cycle rule
/// as the Python version, over a flat copy of the tree (comments count as one each, as they did there).
fn expanded(root: &Element) -> usize {
    struct Flat {
        children: Vec<usize>,
        use_ref: Option<String>,
    }
    fn flatten(e: &Element, flat: &mut Vec<Flat>, ids: &mut HashMap<String, usize>) -> usize {
        let index = flat.len();
        let use_ref = (e.local == "use").then(|| {
            let href = e.get("href").filter(|h| !h.is_empty()).or_else(|| e.get_ns(XLINK, "href"));
            href.unwrap_or_default().trim().to_owned()
        });
        flat.push(Flat { children: Vec::new(), use_ref });
        if let Some(id) = e.get("id").filter(|id| !id.is_empty()) {
            ids.insert(id.to_owned(), index);
        }
        let mut children = Vec::new();
        for child in &e.children {
            match child {
                Node::Element(c) => children.push(flatten(c, flat, ids)),
                Node::Comment(_) => {
                    children.push(flat.len());
                    flat.push(Flat { children: Vec::new(), use_ref: None });
                }
                Node::Text(_) => {}
            }
        }
        flat[index].children = children;
        index
    }
    fn size(
        key: usize,
        flat: &[Flat],
        ids: &HashMap<String, usize>,
        stack: &mut HashSet<usize>,
        memo: &mut HashMap<usize, usize>,
    ) -> usize {
        if stack.contains(&key) {
            return USE_LIMIT + 1;
        }
        if let Some(&known) = memo.get(&key) {
            return known;
        }
        stack.insert(key);
        let mut total: usize = 1;
        for &child in &flat[key].children {
            total = total.saturating_add(size(child, flat, ids, stack, memo));
        }
        if let Some(target) = flat[key].use_ref.as_deref().and_then(|r| r.strip_prefix('#')).and_then(|id| ids.get(id))
        {
            total = total.saturating_add(size(*target, flat, ids, stack, memo));
        }
        stack.remove(&key);
        let capped = total.min(USE_LIMIT + 1);
        memo.insert(key, capped);
        capped
    }
    let mut flat = Vec::new();
    let mut ids = HashMap::new();
    let top = flatten(root, &mut flat, &mut ids);
    size(top, &flat, &ids, &mut HashSet::new(), &mut HashMap::new())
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
    let mut i = 0;
    while i < parent.children.len() {
        let Node::Element(child) = &mut parent.children[i] else {
            i += 1;
            continue;
        };
        let local = child.local.clone();
        let kept_script = allow_script && child.ns == SVG && local == "script";
        let mut problem = if kept_script { None } else { rules::element_problem(&child.ns, &local) };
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
    let mut root = parse(text)?;
    let mut findings = Vec::new();
    if rules::has_doctype(text) {
        findings.push("doctype".to_owned());
    }
    for pi in rules::processing_instructions(text) {
        findings.push(format!("processing instruction {}", rules::head(pi, 60)));
    }
    let (width, height) = (root.get("width"), root.get("height"));
    if rules::size_px(width).max(rules::size_px(height)) > SIZE_LIMIT {
        let show = |v: Option<&str>| v.unwrap_or("None").to_owned();
        return Err(Refused(format!("size over {SIZE_LIMIT} px ({} x {})", show(width), show(height))));
    }
    if expanded(&root) > USE_LIMIT {
        return Err(Refused(format!("<use> expands to over {USE_LIMIT} elements")));
    }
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
