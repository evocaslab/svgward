//! Dark-theme recolouring for SVG files: either a `<style>` block with `@media (prefers-color-scheme: dark)` or
//! direct replacement of colour attributes (for example with `currentColor`).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use crate::rules::{SVG, head};
use crate::tree::{self, Attr, Element, Node};
use crate::{Refused, inspect, inspect_tree, list_repr};

const COLOUR_ATTRS: &[&str] = &["fill", "stroke", "stop-color", "flood-color", "lighting-color", "color"];
const COLOUR_FUNCS: &[&str] = &["rgb(", "rgba(", "hsl(", "hsla(", "hwb(", "lab(", "lch(", "oklab(", "oklch(", "color("];

/// How [`recolour`] applies the colour mappings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    /// Add a `<style>` element with `@media (prefers-color-scheme: dark)` rules and classes on matching elements.
    Media,
    /// Replace matching colour attribute values directly (for example to `currentColor`).
    Replace,
}

/// The recoloured SVG text and how many colour attributes matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeResult {
    /// The resulting SVG text, verified to pass [`inspect`].
    pub output: String,
    /// Number of colour attributes matched.
    pub changes: usize,
}

fn normalize_colour(value: &str) -> String {
    let trimmed = value.trim().to_ascii_lowercase();
    if let Some(hex) = trimmed.strip_prefix('#')
        && matches!(hex.len(), 3 | 4)
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        let mut out = String::with_capacity(1 + hex.len() * 2);
        out.push('#');
        for b in hex.bytes() {
            let c = char::from(b);
            out.push(c);
            out.push(c);
        }
        return out;
    }
    trimmed
}

fn is_safe_colour(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return false;
    }
    if let Some(hex) = trimmed.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    if trimmed.bytes().all(|b| b.is_ascii_alphabetic()) {
        return trimmed.len() <= 32;
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(prefix) = COLOUR_FUNCS.iter().find(|p| lower.starts_with(**p))
        && let Some(inner) = trimmed.get(prefix.len()..).and_then(|rest| rest.strip_suffix(')'))
    {
        return !inner.is_empty()
            && inner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b',' | b'.' | b'%' | b'/' | b'+' | b'-'));
    }
    false
}

fn collect_classes(e: &Element, out: &mut HashSet<String>) {
    if let Some(value) = e.get("class") {
        for class in value.split_whitespace() {
            out.insert(class.to_owned());
        }
    }
    for child in &e.children {
        if let Node::Element(c) = child {
            collect_classes(c, out);
        }
    }
}

fn add_class(e: &mut Element, class_name: &str) {
    if let Some(attr) = e.attrs.iter_mut().find(|a| a.ns.is_empty() && a.local == "class") {
        if !attr.value.split_whitespace().any(|c| c == class_name) {
            if !attr.value.trim().is_empty() {
                attr.value.push(' ');
            }
            attr.value.push_str(class_name);
        }
    } else {
        e.attrs.push(Attr { local: "class".to_owned(), value: class_name.to_owned(), ..Attr::default() });
    }
}

fn match_colour_attr<'a>(attr: &Attr, map: &'a HashMap<String, (String, String)>) -> Option<&'a str> {
    if !attr.ns.is_empty() || !COLOUR_ATTRS.contains(&attr.local.as_str()) {
        return None;
    }
    let norm = normalize_colour(&attr.value);
    let (to, to_norm) = map.get(&norm)?;
    // Setting `color` to `currentColor` makes it inherit its own value and breaks `currentColor` for descendants.
    if norm == *to_norm || (attr.local == "color" && to_norm == "currentcolor") {
        return None;
    }
    Some(to.as_str())
}

fn apply_replace(e: &mut Element, map: &HashMap<String, (String, String)>, changes: &mut usize) {
    for attr in &mut e.attrs {
        if let Some(to) = match_colour_attr(attr, map) {
            attr.value = to.to_owned();
            *changes += 1;
        }
    }
    for child in &mut e.children {
        if let Node::Element(c) = child {
            apply_replace(c, map, changes);
        }
    }
}

struct MediaState {
    existing_classes: HashSet<String>,
    rule_index: HashMap<(String, String), String>,
    rules: Vec<(String, String, String)>,
    next_id: usize,
    changes: usize,
}

impl MediaState {
    fn class_for(&mut self, attr_name: &str, to_colour: &str) -> String {
        let key = (attr_name.to_owned(), to_colour.to_owned());
        if let Some(existing) = self.rule_index.get(&key) {
            return existing.clone();
        }
        let class_name = loop {
            let candidate = format!("svgward-dark-{}", self.next_id);
            self.next_id += 1;
            if self.existing_classes.insert(candidate.clone()) {
                break candidate;
            }
        };
        self.rules.push((class_name.clone(), attr_name.to_owned(), to_colour.to_owned()));
        self.rule_index.insert(key, class_name.clone());
        class_name
    }
}

fn apply_media(e: &mut Element, map: &HashMap<String, (String, String)>, state: &mut MediaState) {
    let mut to_add = Vec::new();
    for attr in &e.attrs {
        if let Some(to) = match_colour_attr(attr, map) {
            to_add.push(state.class_for(&attr.local, to));
            state.changes += 1;
        }
    }
    for class_name in to_add {
        add_class(e, &class_name);
    }
    for child in &mut e.children {
        if let Node::Element(c) = child {
            apply_media(c, map, state);
        }
    }
}

/// Recolour a clean SVG according to `mappings` (`(from, to)` pairs) using `mode`.
///
/// # Errors
/// [`Refused`] if `mappings` is empty, a target colour is not a safe CSS colour, the input is refused or has
/// findings, or the themed output fails [`inspect`].
pub fn recolour(text: &str, mappings: &[(String, String)], mode: ThemeMode) -> Result<ThemeResult, Refused> {
    if mappings.is_empty() {
        return Err(Refused("no colour mappings given".to_owned()));
    }
    let mut map = HashMap::with_capacity(mappings.len());
    for (from, to) in mappings {
        let from_norm = normalize_colour(from);
        if from_norm.is_empty() {
            return Err(Refused("empty source colour".to_owned()));
        }
        let to_trimmed = to.trim();
        if !is_safe_colour(to_trimmed) {
            return Err(Refused(format!("unsafe target colour: {}", head(to_trimmed, 40))));
        }
        map.insert(from_norm, (to_trimmed.to_owned(), normalize_colour(to_trimmed)));
    }

    let (findings, mut root) = inspect_tree(text)?;
    if !findings.is_empty() {
        return Err(Refused(format!("input has findings (run fix first): {}", list_repr(&findings))));
    }

    let changes = match mode {
        ThemeMode::Replace => {
            let mut changes = 0;
            apply_replace(&mut root, &map, &mut changes);
            changes
        }
        ThemeMode::Media => {
            let mut existing_classes = HashSet::new();
            collect_classes(&root, &mut existing_classes);
            let mut state =
                MediaState { existing_classes, rule_index: HashMap::new(), rules: Vec::new(), next_id: 0, changes: 0 };
            apply_media(&mut root, &map, &mut state);
            if !state.rules.is_empty() {
                let mut css = String::from("@media (prefers-color-scheme: dark) {");
                for (class_name, attr_name, to_colour) in &state.rules {
                    let _ = write!(css, " .{class_name} {{ {attr_name}: {to_colour}; }}");
                }
                css.push_str(" }");
                // Last, so that these rules win over the file's own rules of the same specificity.
                root.children.push(Node::Element(Element {
                    prefix: String::new(),
                    ns: SVG.to_owned(),
                    local: "style".to_owned(),
                    attrs: Vec::new(),
                    children: vec![Node::Text(css)],
                }));
            }
            state.changes
        }
    };

    let mut output = tree::serialize(&root);
    if text.ends_with('\n') {
        output.push('\n');
    }
    let after = inspect(&output)?;
    if !after.is_empty() {
        return Err(Refused(format!("themed output has findings: {}", list_repr(&after))));
    }
    Ok(ThemeResult { output, changes })
}

#[cfg(test)]
mod tests {
    use super::{ThemeMode, is_safe_colour, normalize_colour, recolour};
    use crate::inspect;

    const TWO_COLOUR: &str = concat!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">"##,
        r##"<rect width="64" height="64" fill="#ffffff" />"##,
        r##"<path d="M8 8h48v48H8z" fill="#111" stroke="#111111" /></svg>"##,
    );

    #[test]
    fn normalises_short_hex_and_case() {
        assert_eq!(normalize_colour(" #FFF "), "#ffffff");
        assert_eq!(normalize_colour("#aBc"), "#aabbcc");
        assert_eq!(normalize_colour("#1234"), "#11223344");
        assert_eq!(normalize_colour("Black"), "black");
    }

    #[test]
    fn refuses_empty_source_colour() {
        let maps = vec![("  ".to_owned(), "#eee".to_owned())];
        let err = recolour(TWO_COLOUR, &maps, ThemeMode::Media).expect_err("empty source refused");
        assert_eq!(err.0, "empty source colour");
    }

    #[test]
    fn refuses_empty_mappings() {
        let err = recolour(TWO_COLOUR, &[], ThemeMode::Media).expect_err("empty mappings refused");
        assert_eq!(err.0, "no colour mappings given");
    }

    #[test]
    fn rejects_unsafe_target_colours() {
        assert!(is_safe_colour("#eee"));
        assert!(is_safe_colour("currentColor"));
        assert!(is_safe_colour("oklch(0.7 0.15 240)"));
        assert!(!is_safe_colour("url(https://evil.example/x)"));
        assert!(!is_safe_colour("red; } @import 'x'"));
        assert!(!is_safe_colour(""));
    }

    #[test]
    fn media_mode_adds_prefers_color_scheme_and_passes_check() {
        let maps = vec![("#fff".to_owned(), "#111111".to_owned()), ("#111111".to_owned(), "#eeeeee".to_owned())];
        let res = recolour(TWO_COLOUR, &maps, ThemeMode::Media).expect("recolour");
        assert_eq!(res.changes, 3);
        assert!(res.output.contains("@media (prefers-color-scheme: dark)"));
        assert!(res.output.contains("fill: #111111;"));
        assert!(res.output.contains("fill: #eeeeee;"));
        assert!(res.output.contains("stroke: #eeeeee;"));
        assert_eq!(inspect(&res.output), Ok(vec![]));
    }

    #[test]
    fn replace_mode_rewrites_to_current_color_and_passes_check() {
        let maps = vec![("#111".to_owned(), "currentColor".to_owned())];
        let res = recolour(TWO_COLOUR, &maps, ThemeMode::Replace).expect("recolour");
        assert_eq!(res.changes, 2);
        assert!(!res.output.contains("<style>"));
        assert!(res.output.contains(r#"fill="currentColor""#));
        assert!(res.output.contains(r#"stroke="currentColor""#));
        assert_eq!(inspect(&res.output), Ok(vec![]));
    }

    #[test]
    fn refuses_dirty_input_and_unsafe_target() {
        let dirty = r##"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script><rect fill="#111" /></svg>"##;
        let maps = vec![("#111".to_owned(), "#eee".to_owned())];
        let err = recolour(dirty, &maps, ThemeMode::Media).expect_err("dirty input refused");
        assert!(err.0.contains("input has findings"));

        let bad_maps = vec![("#111".to_owned(), "url(https://evil.example/x)".to_owned())];
        let err = recolour(TWO_COLOUR, &bad_maps, ThemeMode::Media).expect_err("unsafe colour refused");
        assert!(err.0.contains("unsafe target colour"));
    }

    /// A target that looks like a colour function may still be something the check refuses in the CSS that the media
    /// mode writes. In an attribute it is only a colour that no browser reads.
    #[test]
    fn refuses_output_that_has_findings() {
        let maps = vec![("#111".to_owned(), "color(-moz-binding)".to_owned())];
        let err = recolour(TWO_COLOUR, &maps, ThemeMode::Media).expect_err("themed output refused");
        assert!(err.0.starts_with("themed output has findings"), "{}", err.0);
    }

    #[test]
    fn media_mode_skips_attribute_already_at_target() {
        let maps = vec![("#111".to_owned(), "#111".to_owned())];
        let res = recolour(TWO_COLOUR, &maps, ThemeMode::Media).expect("recolour");
        assert_eq!(res.changes, 0);
        assert!(!res.output.contains("<style>"));
        assert!(!res.output.contains("class="));
    }

    #[test]
    fn replace_mode_skips_equivalent_target_spelling() {
        let maps = vec![("#111".to_owned(), "#111".to_owned()), ("#ffffff".to_owned(), "#FFF".to_owned())];
        let res = recolour(TWO_COLOUR, &maps, ThemeMode::Replace).expect("recolour");
        assert_eq!(res.changes, 0);
        assert_eq!(res.output, TWO_COLOUR);
    }

    #[test]
    fn does_not_rewrite_color_attribute_to_current_color() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" color="#111"><rect fill="#111" /></svg>"##;
        let maps = vec![("#111".to_owned(), "currentColor".to_owned())];

        let replaced = recolour(svg, &maps, ThemeMode::Replace).expect("replace");
        assert_eq!(replaced.changes, 1);
        assert!(replaced.output.contains(r##"color="#111""##));
        assert!(replaced.output.contains(r#"fill="currentColor""#));

        let media = recolour(svg, &maps, ThemeMode::Media).expect("media");
        assert_eq!(media.changes, 1);
        assert!(!media.output.contains("color: currentColor"));
        assert!(media.output.contains("fill: currentColor;"));

        let concrete = vec![("#111".to_owned(), "#eee".to_owned())];
        let replaced_concrete = recolour(svg, &concrete, ThemeMode::Replace).expect("replace concrete");
        assert_eq!(replaced_concrete.changes, 2);
        assert!(replaced_concrete.output.contains(r##"color="#eee""##));
    }
}
