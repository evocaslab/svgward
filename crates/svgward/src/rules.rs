//! The allowlist: elements, attributes, namespaces, URL schemes and CSS, and the finding text for each breach.
//!
//! The patterns are the Python version's, rewritten for the `regex` crate, which has no backreferences and no
//! lookaround: `url\(\s*(['"]?)(.*?)\1\s*\)` became three alternatives in the same order (leftmost-first, so the
//! match is the one Python's backtracking found), and the processing-instruction lookahead `(?!xml\s)` is a check on
//! each match in [`processing_instructions`].

use std::sync::LazyLock;

use regex::Regex;

use crate::css;
use crate::pyrepr::str_repr;

/// The SVG namespace.
pub const SVG: &str = "http://www.w3.org/2000/svg";
/// The `XLink` namespace (`xlink:href`).
pub const XLINK: &str = "http://www.w3.org/1999/xlink";
/// The XML namespace (`xml:space`, `xml:lang`).
pub const XML: &str = "http://www.w3.org/XML/1998/namespace";

#[rustfmt::skip]
const ELEMENTS: &[&str] = &[
    "svg", "g", "defs", "symbol", "use", "title", "desc", "switch", "view",
    "path", "rect", "circle", "ellipse", "line", "polyline", "polygon",
    "text", "tspan", "textPath",
    "linearGradient", "radialGradient", "stop", "pattern", "clipPath", "mask", "marker",
    "image", "style", "a",
    "animate", "animateMotion", "animateTransform", "mpath", "set",
    "filter", "feBlend", "feColorMatrix", "feComponentTransfer", "feComposite", "feConvolveMatrix",
    "feDiffuseLighting", "feDisplacementMap", "feDistantLight", "feDropShadow", "feFlood", "feFuncA",
    "feFuncB", "feFuncG", "feFuncR", "feGaussianBlur", "feMerge", "feMergeNode", "feMorphology",
    "feOffset", "fePointLight", "feSpecularLighting", "feSpotLight", "feTile", "feTurbulence",
];

#[rustfmt::skip]
const ATTRIBUTES: &[&str] = &[
    // core, structure, accessibility
    "id", "class", "style", "lang", "tabindex", "role", "focusable", "version", "baseProfile",
    "viewBox", "preserveAspectRatio", "x", "y", "width", "height", "transform", "href",
    "x1", "x2", "y1", "y2", "cx", "cy", "r", "rx", "ry", "fx", "fy", "fr", "d", "points", "pathLength",
    "dx", "dy", "rotate", "textLength", "lengthAdjust", "startOffset", "method", "spacing", "side",
    "gradientUnits", "gradientTransform", "spreadMethod", "offset",
    "patternUnits", "patternContentUnits", "patternTransform",
    "clipPathUnits", "maskUnits", "maskContentUnits",
    "markerUnits", "markerWidth", "markerHeight", "refX", "refY", "orient",
    "requiredExtensions", "systemLanguage", "target", "rel", "download", "hreflang", "type", "media",
    // presentation
    "fill", "fill-opacity", "fill-rule", "stroke", "stroke-width", "stroke-opacity", "stroke-linecap",
    "stroke-linejoin", "stroke-miterlimit", "stroke-dasharray", "stroke-dashoffset", "opacity", "color",
    "clip-path", "clip-rule", "mask", "filter", "marker-start", "marker-mid", "marker-end",
    "stop-color", "stop-opacity", "flood-color", "flood-opacity", "lighting-color",
    "display", "visibility", "overflow", "vector-effect", "paint-order", "shape-rendering",
    "text-rendering", "image-rendering", "color-interpolation", "color-interpolation-filters",
    "mix-blend-mode", "isolation", "font-family", "font-size", "font-weight", "font-style",
    "font-variant", "font-stretch", "letter-spacing", "word-spacing", "text-anchor", "text-decoration",
    "dominant-baseline", "alignment-baseline", "baseline-shift", "writing-mode", "direction",
    "unicode-bidi", "white-space",
    // filters
    "filterUnits", "primitiveUnits", "in", "in2", "result", "stdDeviation", "edgeMode", "mode",
    "operator", "k1", "k2", "k3", "k4", "values", "tableValues", "slope", "intercept", "amplitude",
    "exponent", "kernelMatrix", "kernelUnitLength", "order", "divisor", "bias", "targetX", "targetY",
    "preserveAlpha", "surfaceScale", "diffuseConstant", "specularConstant", "specularExponent",
    "scale", "xChannelSelector", "yChannelSelector", "radius", "baseFrequency", "numOctaves", "seed",
    "stitchTiles", "azimuth", "elevation", "z", "pointsAtX", "pointsAtY", "pointsAtZ",
    "limitingConeAngle",
    // animation attributes; the value of attributeName is checked too
    "attributeName", "attributeType", "begin", "dur", "end", "min", "max", "restart", "repeatCount",
    "repeatDur", "calcMode", "keyTimes", "keySplines", "keyPoints", "from", "to", "by", "additive",
    "accumulate", "path",
];

const EDITOR_NS: &[&str] = &["inkscape", "sodipodi", "adobe", "illustrator", "sketch", "figma", "bohemiancoding"];

/// Every pattern, compiled once.
struct Patterns {
    safe_data: Regex,
    url_fn: Regex,
    css_escape: Regex,
    css_bad: Regex,
    entity: Regex,
    doctype: Regex,
    declaration: Regex,
}

#[expect(clippy::expect_used, reason = "constant patterns; every one runs in the unit tests")]
fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a constant pattern compiles")
}

static PATTERNS: LazyLock<Patterns> = LazyLock::new(|| Patterns {
    safe_data: re(r"(?i)\A(?:data:image/(png|jpeg|gif|webp);base64,[a-z0-9+/=\s]*)\z"),
    url_fn: re(r#"(?is)url\(\s*(?:'(.*?)'\s*\)|"(.*?)"\s*\)|(.*?)\s*\))"#),
    css_escape: re(r"(?s)\\([0-9a-fA-F]{1,6})\s?|\\(.)"),
    css_bad: re(r"(?i)@import|@font-face|expression\s*\(|javascript:|-moz-binding|behavior\s*:"),
    entity: re(r"(?i)<!ENTITY"),
    doctype: re(r"(?i)<!DOCTYPE"),
    declaration: re(concat!(
        r#"\A<\?xml[ \t\r\n]+version[ \t\r\n]*=[ \t\r\n]*(?:"1\.[0-9]+"|'1\.[0-9]+')"#,
        r#"(?:[ \t\r\n]+encoding[ \t\r\n]*=[ \t\r\n]*(?:"[A-Za-z0-9._-]+"|'[A-Za-z0-9._-]+'))?"#,
        r#"(?:[ \t\r\n]+standalone[ \t\r\n]*=[ \t\r\n]*(?:"(?:yes|no)"|'(?:yes|no)'))?[ \t\r\n]*\?>"#,
    )),
});

/// The first `n` characters (Python's `s[:n]`).
pub fn head(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |(i, _)| &s[..i])
}

/// The text has an entity declaration (XXE, billion laughs): refused before parsing.
pub fn has_entity(text: &str) -> bool {
    PATTERNS.entity.is_match(text)
}

/// The text has a DOCTYPE anywhere.
pub fn has_doctype(text: &str) -> bool {
    PATTERNS.doctype.is_match(text)
}

/// Every processing instruction except the XML declaration. One ends at the first `?>`; a lone `>` is part of it.
pub fn processing_instructions(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut pos = 0;
    let mut end = 0; // after a `?>`, kept while it is ahead: every byte is read once
    while let Some(start) = text[pos..].find("<?").map(|at| pos + at) {
        if end < start + 4 {
            let Some(at) = text[start + 2..].find("?>") else { break };
            end = start + 2 + at + 2;
        }
        let instruction = &text[start..end];
        let name = instruction.get(2..5).is_some_and(|name| name.eq_ignore_ascii_case("xml"));
        if name && instruction[5..].starts_with(char::is_whitespace) {
            pos = start + 1; // the declaration: try the next position
        } else {
            found.push(instruction);
            pos = end;
        }
    }
    found
}

/// The XML declaration, when it is not written as XML 1.0 wants it. HTML ends it at the first `>`, so what follows a
/// `>` inside it would be shown in a page.
pub fn malformed_declaration(text: &str) -> Option<&str> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let named = body.strip_prefix("<?xml").is_some_and(|rest| rest.starts_with(char::is_whitespace));
    if !named || PATTERNS.declaration.is_match(body) {
        return None;
    }
    let end = body.find("?>").map_or(body.len(), |at| at + 2);
    Some(&body[..end])
}

/// Why a comment cannot stay, or None. The HTML parser ends `<!-->` and `<!--->` at once, so what follows would be
/// markup in a page; a sheet read as raw text ends at `</`; and the doctype and instruction checks read the whole text.
pub fn comment_problem(comment: &str, in_style: bool) -> Option<String> {
    let ends_early = comment.starts_with('>') || comment.starts_with("->");
    let bad = ends_early || comment.contains("<?") || has_doctype(comment) || (in_style && comment.contains("</"));
    bad.then(|| format!("comment {}", str_repr(head(comment, 60))))
}

/// A URL as a browser reads it: control characters and whitespace removed, lower case.
fn compact(value: &str) -> String {
    value.chars().filter(|&c| c > ' ').collect::<String>().to_lowercase()
}

/// The URL points inside the file.
pub fn local_ref(value: &str) -> bool {
    compact(value).starts_with('#')
}

/// The text with escapes replaced, for the patterns.
fn unescape(text: &str) -> String {
    PATTERNS
        .css_escape
        .replace_all(text, |c: &regex::Captures<'_>| {
            c.get(1).map_or_else(
                || c.get(2).map_or_else(String::new, |m| m.as_str().to_owned()),
                |hex| {
                    u32::from_str_radix(hex.as_str(), 16)
                        .ok()
                        .filter(|&code| code > 0)
                        .and_then(char::from_u32)
                        .map_or_else(String::new, String::from)
                },
            )
        })
        .into_owned()
}

/// The `url(...)` argument of each match, whichever of the three quoting forms matched.
fn url_args(text: &str) -> impl Iterator<Item = &str> {
    PATTERNS
        .url_fn
        .captures_iter(text)
        .filter_map(|c| c.get(1).or_else(|| c.get(2)).or_else(|| c.get(3)).map(|m| m.as_str()))
}

/// Why this CSS is unsafe (an `@import`, a remote `url()`, a font, script), or None.
///
/// Two readings, either one is enough: the patterns over the decoded text (which also see inside strings) and the
/// tokens of [`css::scan`].
pub fn css_problem(text: &str) -> Option<String> {
    if text.contains("</") {
        return Some("holds an end tag (</)".to_owned()); // the end of the sheet, where it is read as raw text
    }
    let scan = css::scan(text);
    let decoded = unescape(&scan.uncommented);
    if let Some(bad) = PATTERNS.css_bad.find(&decoded) {
        return Some(bad.as_str().trim().to_lowercase());
    }
    let remote = url_args(&decoded).find(|arg| !local_ref(arg));
    remote.map(|arg| format!("url({})", head(arg, 60))).or(scan.fetch)
}

/// Why this href is not allowed on this element, or None.
fn href_problem(element: &str, value: &str) -> Option<String> {
    let url = compact(value);
    if url.starts_with('#') {
        return None;
    }
    if element == "a" && ["https:", "http:", "mailto:"].iter().any(|s| url.starts_with(s)) {
        return None;
    }
    if element == "image" && PATTERNS.safe_data.is_match(value.trim()) {
        return None;
    }
    Some(format!("href {}", str_repr(head(value, 60))))
}

/// Why an attribute name is not allowed (a foreign namespace, a handler, not listed), or None.
fn name_problem(ns: &str, local: &str) -> Option<String> {
    if ns == XML && (local == "space" || local == "lang") {
        return None;
    }
    if !ns.is_empty() {
        return Some(format!("attribute {{{ns}}}{local}"));
    }
    if local.to_lowercase().starts_with("on") {
        return Some(format!("handler {local}"));
    }
    if local.starts_with("data-") || local.starts_with("aria-") || ATTRIBUTES.contains(&local) {
        return None;
    }
    Some(format!("attribute {local}"))
}

/// Why this attribute (namespace, local name, value) is not allowed on the element `tag`, or None.
pub fn attr_problem(tag: &str, ns: &str, local: &str, value: &str) -> Option<String> {
    if (ns == XLINK || ns.is_empty()) && local == "href" {
        return href_problem(tag, value);
    }
    if let Some(problem) = name_problem(ns, local) {
        return Some(problem);
    }
    if local == "style" {
        return css_problem(value).map(|p| format!("style {p}"));
    }
    let compacted = compact(value);
    let animated = compacted.rsplit(':').next().unwrap_or_default();
    if local == "attributeName" && (animated == "href" || animated == "style" || animated.starts_with("on")) {
        return Some(format!("animates {value}"));
    }
    // A browser reads presentation and animation values as CSS, so escapes and image functions work there too.
    let remote = url_args(value).find(|arg| !local_ref(arg)).map(|arg| format!("url({})", head(arg, 60)));
    remote.or_else(|| value_fetch(local, value)).map(|p| format!("{local} {p}"))
}

/// Why HTML reads this attribute as something else than XML does, when neither reading is unsafe: `html` has line
/// breaks and tabs where the parsed value has spaces.
pub fn reading_problem(ns: &str, local: &str, html: &str) -> Option<String> {
    let breaks = ['\n', '\t'];
    let url = html.trim_matches(|c| c <= ' ');
    let split = match local {
        "id" | "attributeName" => html.contains(breaks),
        "href" => url.starts_with('#') && url.contains(breaks),
        _ if !ns.is_empty() || local.starts_with("data-") || local.starts_with("aria-") => false,
        "values" => html.split(';').any(|item| css::scan(item).broken),
        _ => css::scan(html).broken,
    };
    split.then(|| format!("{local} has a line break or tab that HTML keeps"))
}

/// What an attribute value could load when read as CSS. The animation list `values` is split at `;` first, so a quote
/// or a comment mark in one item does not hide the next.
fn value_fetch(local: &str, value: &str) -> Option<String> {
    let whole = css::scan(value).fetch;
    if local != "values" {
        return whole;
    }
    whole.or_else(|| value.split(';').find_map(|item| css::scan(item).fetch))
}

/// The finding for an element that is not allowed, or None when it is: `element <x> (ns)` or `metadata <x> (ns)`.
pub fn element_problem(ns: &str, local: &str) -> Option<String> {
    if ns == SVG && ELEMENTS.contains(&local) {
        return None;
    }
    let editor = EDITOR_NS.iter().any(|p| ns.contains(p));
    let kind = if editor || local == "metadata" { "metadata" } else { "element" };
    let suffix = if ns.is_empty() || ns == SVG { String::new() } else { format!(" ({ns})") };
    Some(format!("{kind} <{local}>{suffix}"))
}

#[cfg(test)]
mod tests {
    use super::{css_problem, head, malformed_declaration, processing_instructions};

    #[test]
    fn patterns_compile_and_match_like_python() {
        assert_eq!(css_problem("a { fill: url( '#g' ) }"), None);
        assert_eq!(css_problem("@\\69 mport 'x'").as_deref(), Some("@import"));
        assert_eq!(css_problem("a{b:url(\"https://e/x\")}").as_deref(), Some("url(https://e/x)"));
        assert_eq!(
            processing_instructions("<?xml version='1.0'?><?XML-x a?><?xml <?b?>"),
            vec!["<?XML-x a?>", "<?b?>"]
        );
        assert_eq!(processing_instructions("<??><?a?><?>?><?"), vec!["<??>", "<?a?>", "<?>?>"]);
        assert_eq!(malformed_declaration("<?xml version='1.0'?><a/>"), None);
        assert_eq!(malformed_declaration("<?xml version='1.0>'?><a/>"), Some("<?xml version='1.0>'?>"));
        assert_eq!(head("привіт", 3), "при");
    }
}
