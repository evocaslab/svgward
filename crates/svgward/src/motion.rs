//! Motion rules for an animated SVG: a reduced-motion rule, no endless loop, no flashing, listed durations and only
//! compositor properties in keyframes (WCAG 2.2.2 and 2.3.1).
//!
//! A lint over the authored file, not a safety boundary: it reads the declarations as written (custom properties are
//! resolved), it does not compute the cascade, and many steps inside one long cycle are not counted as flashes.

use std::collections::HashMap;

use crate::css;
use crate::rules::{SVG, head};
use crate::tree::{Element, Node};

/// Shorter than this, repeated, is more than 3 flashes a second.
const FLASH_MS: f64 = 333.0;
/// How often a short cycle may run before it counts as flashing.
const FLASH_REPEATS: f64 = 3.0;

/// The properties keyframes may animate (none of them moves the layout).
const KEYFRAME_PROPS: [&str; 8] = [
    "transform",
    "translate",
    "rotate",
    "scale",
    "opacity",
    "fill-opacity",
    "stroke-opacity",
    "animation-timing-function",
];

struct Declaration {
    name: String,
    value: String,
    important: bool,
}

/// One rule block: the preludes of the blocks around it (outermost first, itself last) and its declarations.
struct Rule {
    context: Vec<String>,
    decls: Vec<Declaration>,
}

impl Rule {
    fn within(&self, test: impl Fn(&str) -> bool) -> bool {
        self.context.iter().any(|prelude| test(prelude))
    }

    fn in_keyframes(&self) -> bool {
        self.within(|p| p.starts_with('@') && p.split_whitespace().next().is_some_and(|w| w.ends_with("keyframes")))
    }

    fn in_reduced_motion(&self) -> bool {
        self.within(|p| p.starts_with("@media") && p.contains("prefers-reduced-motion"))
    }

    fn starts_motion(&self) -> bool {
        self.decls.iter().any(|decl| match decl.property() {
            "animation" | "animation-name" | "transition" | "transition-property" => {
                !decl.value.eq_ignore_ascii_case("none")
            }
            "transition-duration" => has_duration(&decl.value),
            _ => false,
        })
    }

    /// The override that stops motion; what it declares is not an animation to judge.
    fn stops_motion(&self) -> bool {
        self.within(|p| {
            let compact: String = p.chars().filter(|c| !c.is_whitespace()).collect();
            compact.starts_with("@media") && compact.contains("prefers-reduced-motion:reduce")
        })
    }
}

impl Declaration {
    fn property(&self) -> &str {
        self.name.strip_prefix("-webkit-").unwrap_or(&self.name)
    }
}

fn declaration(segment: &str, decls: &mut Vec<Declaration>) {
    if let Some((name, value)) = segment.split_once(':') {
        let name = name.trim();
        let name = if name.starts_with("--") { name.to_owned() } else { name.to_ascii_lowercase() };
        let value = value.trim();
        let (value, important) = match value.rsplit_once('!') {
            Some((before, flag)) if flag.trim().eq_ignore_ascii_case("important") => (before.trim_end(), true),
            _ => (value, false),
        };
        if !name.is_empty() {
            decls.push(Declaration { name, value: value.to_owned(), important });
        }
    }
}

/// A block that is still open: its prelude and the declarations read so far.
#[derive(Default)]
struct Open {
    prelude: String,
    decls: Vec<Declaration>,
}

/// An explicit stack of open blocks, so deep nesting cannot overflow.
#[derive(Default)]
struct Splitter {
    outer: Open,
    stack: Vec<Open>,
    done: Vec<Rule>,
    segment: String,
}

impl Splitter {
    fn end_declaration(&mut self) {
        let block = self.stack.last_mut().unwrap_or(&mut self.outer);
        declaration(&self.segment, &mut block.decls);
        self.segment.clear();
    }

    fn open(&mut self) {
        let prelude = self.segment.trim().to_ascii_lowercase();
        self.stack.push(Open { prelude, decls: Vec::new() });
        self.segment.clear();
    }

    fn close(&mut self) {
        let context = self.stack.iter().map(|block| block.prelude.clone()).collect();
        if let Some(mut block) = self.stack.pop() {
            declaration(&self.segment, &mut block.decls);
            self.done.push(Rule { context, decls: block.decls });
        }
        self.segment.clear();
    }
}

/// Split a sheet or a declaration list into its blocks.
fn blocks(sheet: &str) -> Vec<Rule> {
    let mut split = Splitter::default();
    let (mut quote, mut escaped, mut parens) = (None::<char>, false, 0_usize);
    for c in css::scan(sheet).uncommented.chars() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if let Some(open) = quote {
            if c == open || c == '\n' {
                quote = None;
            }
        } else {
            match c {
                '"' | '\'' => quote = Some(c),
                '(' => parens += 1,
                ')' => parens = parens.saturating_sub(1),
                '{' if parens == 0 => {
                    split.open();
                    continue;
                }
                ';' if parens == 0 => {
                    split.end_declaration();
                    continue;
                }
                '}' if parens == 0 => {
                    split.close();
                    continue;
                }
                _ => {}
            }
        }
        split.segment.push(c);
    }
    split.end_declaration();
    split.done.push(Rule { context: Vec::new(), decls: split.outer.decls });
    split.done
}

/// Split at `separator` outside parentheses; empty pieces are dropped.
fn split_top(value: &str, separator: impl Fn(char) -> bool) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut parens, mut start) = (0_usize, 0);
    for (i, c) in value.char_indices() {
        match c {
            '(' => parens += 1,
            ')' => parens = parens.saturating_sub(1),
            c if parens == 0 && separator(c) => {
                parts.push(&value[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&value[start..]);
    parts.into_iter().map(str::trim).filter(|p| !p.is_empty()).collect()
}

/// Replace `var(--name, fallback)` by the property's value, a few levels deep.
fn resolve(value: &str, custom: &HashMap<String, String>, depth: u8) -> String {
    let Some(start) = value.find("var(") else { return value.to_owned() };
    let inner_start = start + 4;
    let mut parens = 0_usize;
    let end = value[inner_start..].char_indices().find_map(|(i, c)| match c {
        '(' => {
            parens += 1;
            None
        }
        ')' if parens == 0 => Some(inner_start + i),
        ')' => {
            parens -= 1;
            None
        }
        _ => None,
    });
    let Some(end) = end else { return value.to_owned() };
    if depth == 0 {
        return value.to_owned();
    }
    let inner = &value[inner_start..end];
    let (name, fallback) = inner.split_once(',').unwrap_or((inner, ""));
    let replacement = custom.get(name.trim()).map_or(fallback, String::as_str);
    let joined = format!("{}{}{}", &value[..start], replacement, &value[end + 1..]);
    if joined.len() > 4096 {
        return value.to_owned(); // a property that expands itself
    }
    resolve(&joined, custom, depth - 1)
}

/// A CSS time or SMIL clock value (`2s`, `200ms`, `1.5`, when `bare` allows seconds without a unit) in milliseconds.
fn millis(token: &str, bare: bool) -> Option<f64> {
    let token = token.trim().to_ascii_lowercase();
    let (number, factor) = if let Some(n) = token.strip_suffix("ms") {
        (n, 1.0)
    } else if let Some(n) = token.strip_suffix('s') {
        (n, 1000.0)
    } else if let Some(n) = token.strip_suffix("min") {
        (n, 60_000.0)
    } else if bare {
        (token.as_str(), 1000.0)
    } else {
        return None;
    };
    number.parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| n * factor)
}

/// One running animation as declared: its cycle and how often it runs (`f64::INFINITY` for ever).
#[derive(Default)]
struct Cycle {
    duration: Option<f64>,
    count: Option<f64>,
}

fn count_of(token: &str) -> Option<f64> {
    if token.eq_ignore_ascii_case("infinite") || token.eq_ignore_ascii_case("indefinite") {
        return Some(f64::INFINITY);
    }
    token.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// A `transition-duration` value that is not `none` and not all zero.
fn has_duration(value: &str) -> bool {
    !value.eq_ignore_ascii_case("none")
        && split_top(value, |c| c == ',').into_iter().any(|t| millis(t, true).is_none_or(|ms| ms > 0.0))
}

/// A third time invalidates the whole list, including any items before it.
fn shorthand(value: &str) -> Option<Vec<Cycle>> {
    let mut cycles = Vec::new();
    for item in split_top(value, |c| c == ',') {
        let tokens = split_top(item, char::is_whitespace);
        let mut times = tokens.iter().filter_map(|t| millis(t, false));
        let duration = times.next();
        if duration.is_some_and(|ms| ms < 0.0) || times.nth(1).is_some() {
            return None;
        }
        cycles.push(Cycle { duration, count: tokens.iter().find_map(|t| count_of(t)) });
    }
    (!cycles.is_empty()).then_some(cycles)
}

/// Apply normal declarations first, preserving source order within each priority.
fn cycles(rule: &Rule, custom: &HashMap<String, String>) -> Vec<Cycle> {
    let mut found: Vec<Cycle> = Vec::new();
    let (mut durations, mut counts) = (Vec::new(), Vec::new());
    let normal = rule.decls.iter().filter(|d| !d.important);
    let important = rule.decls.iter().filter(|d| d.important);
    for decl in normal.chain(important) {
        let value = resolve(&decl.value, custom, 5);
        match decl.property() {
            "animation" => {
                let Some(items) = shorthand(&value) else { continue };
                found = items;
                durations.clear();
                counts.clear();
            }
            "animation-duration" => {
                let parsed: Option<Vec<f64>> =
                    split_top(&value, |c| c == ',').iter().map(|t| millis(t, false).filter(|&ms| ms >= 0.0)).collect();
                if let Some(items) = parsed.filter(|items| !items.is_empty()) {
                    durations = items;
                }
            }
            "animation-iteration-count" => {
                let parsed: Option<Vec<f64>> =
                    split_top(&value, |c| c == ',').iter().map(|t| count_of(t).filter(|&n| n >= 0.0)).collect();
                if let Some(items) = parsed.filter(|items| !items.is_empty()) {
                    counts = items;
                }
            }
            _ => {}
        }
    }
    found.resize_with(found.len().max(durations.len()).max(counts.len()), Cycle::default);
    for (i, cycle) in found.iter_mut().enumerate() {
        if let Some(duration) = durations.get(i % durations.len().max(1)).copied() {
            cycle.duration = Some(duration);
        }
        if let Some(count) = counts.get(i % counts.len().max(1)).copied() {
            cycle.count = Some(count);
        }
    }
    found
}

/// Seconds, as a person writes them.
fn seconds(ms: f64) -> String {
    format!("{} s", ms / 1000.0)
}

struct Judge<'a> {
    durations_ms: &'a [f64],
    findings: Vec<String>,
}

impl Judge<'_> {
    fn add(&mut self, finding: String) {
        if !self.findings.contains(&finding) {
            self.findings.push(finding);
        }
    }

    fn keyframe(&mut self, rule: &Rule) {
        for decl in &rule.decls {
            let name = &decl.name;
            if !name.starts_with("--") && !KEYFRAME_PROPS.contains(&name.as_str()) {
                self.add(format!("keyframes animate {} (only transform and opacity)", head(name, 40)));
            }
        }
    }

    fn smil(&mut self, smil: &SmilAnimation) {
        if let Some(name) = smil.attribute.as_deref().filter(|_| smil.tag == "animate")
            && !KEYFRAME_PROPS.contains(&name)
        {
            self.add(format!("<animate> animates {} (only transform and opacity)", head(name, 40)));
        }
        self.cycle(&Cycle { duration: smil.duration, count: smil.count });
    }

    fn cycle(&mut self, cycle: &Cycle) {
        let endless = cycle.count.is_some_and(f64::is_infinite);
        if endless {
            self.add("endless animation: a loop over 5 s needs an end".to_owned());
        }
        let Some(duration) = cycle.duration.filter(|&d| d > 0.0) else { return };
        if duration < FLASH_MS && cycle.count.is_some_and(|n| n > FLASH_REPEATS) {
            self.add(format!("flash risk: a cycle of {} repeats", seconds(duration)));
        }
        if !self.durations_ms.iter().any(|&d| (d - duration).abs() < 0.5) {
            self.add(format!("duration {} is not in the list", seconds(duration)));
        }
    }
}

struct Collected {
    css: Vec<Rule>,
    smil: Vec<SmilAnimation>,
}

struct SmilAnimation {
    tag: String,
    attribute: Option<String>,
    duration: Option<f64>,
    count: Option<f64>,
}

fn collect(e: &Element, out: &mut Collected) {
    if e.ns == SVG && e.local == "style" {
        out.css.extend(blocks(&e.own_text()));
    }
    if let Some(style) = e.get("style") {
        out.css.extend(blocks(style));
    }
    if e.ns == SVG && matches!(e.local.as_str(), "animate" | "animateMotion" | "animateTransform" | "set") {
        out.smil.push(SmilAnimation {
            tag: e.local.clone(),
            attribute: e.get("attributeName").map(str::to_owned),
            duration: e.get("dur").and_then(|d| millis(d, true)),
            count: e
                .get("repeatCount")
                .and_then(count_of)
                .or_else(|| e.get("repeatDur").filter(|d| d.trim() == "indefinite").map(|_| f64::INFINITY)),
        });
    }
    for child in &e.children {
        if let Node::Element(c) = child {
            collect(c, out);
        }
    }
}

/// Every motion finding of a document; none for a file that does not move.
pub fn findings(root: &Element, durations_ms: &[f64]) -> Vec<String> {
    let mut all = Collected { css: Vec::new(), smil: Vec::new() };
    collect(root, &mut all);
    let custom: HashMap<String, String> = all
        .css
        .iter()
        .filter(|r| !r.stops_motion())
        .flat_map(|r| &r.decls)
        .filter(|d| d.name.starts_with("--"))
        .map(|d| (d.name.clone(), d.value.clone()))
        .collect();
    let mut judge = Judge { durations_ms, findings: Vec::new() };
    let mut moves = false;
    let mut reduced_rule = false;
    for rule in &all.css {
        reduced_rule |= rule.in_reduced_motion();
        if rule.in_keyframes() {
            judge.keyframe(rule);
        } else if !rule.stops_motion() {
            moves |= rule.starts_motion();
            for cycle in cycles(rule, &custom) {
                judge.cycle(&cycle);
            }
        }
    }
    if moves && !reduced_rule {
        judge.add("animation without a prefers-reduced-motion rule".to_owned());
    }
    if !all.smil.is_empty() {
        judge.add("SMIL animation: CSS cannot stop it under prefers-reduced-motion".to_owned());
    }
    for smil in &all.smil {
        judge.smil(smil);
    }
    judge.findings
}

#[cfg(test)]
mod tests {
    use super::findings;
    use crate::profile::DURATIONS_MS;
    use crate::tree;

    const NONE: [&str; 0] = [];

    fn check(css: &str) -> Vec<String> {
        let text = format!("<svg xmlns=\"http://www.w3.org/2000/svg\"><style>{css}</style><rect/></svg>");
        tree::parse(&text).map_or_else(|e| vec![e.0], |p| findings(&p.root, &DURATIONS_MS))
    }

    #[test]
    fn invalid_or_lower_priority_shorthand_cannot_hide_motion() {
        let reduced = "@media (prefers-reduced-motion: reduce){rect{animation:none}}";
        for decl in [
            "animation:b 0.2s 5;animation:1s 2s 3s",
            "animation-duration:0.2s !important;animation-iteration-count:5 !important;animation:b 2s",
            "animation-duration:0.2s !important;animation:b 2s 5",
            "animation:b 0.2s 5 !important;animation-duration:2s",
        ] {
            assert_eq!(check(&format!("rect{{{decl}}} {reduced}")), vec!["flash risk: a cycle of 0.2 s repeats"]);
        }
        assert_eq!(
            check(&format!("rect{{animation:b 2s infinite;animation:a 2s, b 1s 2s 3s}} {reduced}")),
            vec!["endless animation: a loop over 5 s needs an end"]
        );
        assert_eq!(check(&format!("rect{{animation:b 0.2s 5;animation:b 2s 1s}} {reduced}")), NONE);
    }

    #[test]
    fn shorthand_and_longhands_in_one_rule_merge() {
        let reduced = "@media (prefers-reduced-motion: reduce){rect{animation:none}}";
        assert_eq!(
            check(&format!("rect{{animation:b 0.2s;animation-iteration-count:5}} {reduced}")),
            vec!["flash risk: a cycle of 0.2 s repeats"]
        );
        assert_eq!(
            check(&format!("rect{{animation:b infinite;animation-duration:0.2s}} {reduced}")),
            vec!["endless animation: a loop over 5 s needs an end", "flash risk: a cycle of 0.2 s repeats"]
        );
        assert_eq!(
            check(&format!("rect{{animation:a 0.2s, b 2s;animation-iteration-count:5}} {reduced}")),
            vec!["flash risk: a cycle of 0.2 s repeats"]
        );
        assert_eq!(check(&format!("rect{{animation-duration:0.2s;animation:b 2s 5}} {reduced}")), NONE);
        assert_eq!(check(&format!("rect{{animation:b 0.2s 5;animation-duration:2s}} {reduced}")), NONE);
    }

    #[test]
    fn transition_longhands_count_as_motion() {
        let missing = vec!["animation without a prefers-reduced-motion rule"];
        for decl in [
            "transition-property:opacity",
            "transition-duration:0.2s",
            "-webkit-transition-property:opacity",
            "-webkit-transition-duration:0.2s",
        ] {
            assert_eq!(check(&format!("rect{{{decl}}}")), missing, "{decl}");
        }
        assert_eq!(check("rect{transition-property:none;transition-duration:0s}"), NONE);
        assert_eq!(check("rect{transition-duration:0ms}"), NONE);
    }

    #[test]
    fn invalid_longhand_does_not_overwrite_valid_one() {
        let reduced = "@media (prefers-reduced-motion: reduce){rect{animation:none}}";
        for decl in [
            "animation-duration:0.2s;animation-iteration-count:5;animation-iteration-count:bogus",
            "animation-duration:0.2s;animation-iteration-count:5;animation-iteration-count:2, bogus",
            "animation-duration:0.2s;animation-iteration-count:5;animation-iteration-count:-1",
            "animation-duration:0.2s;animation-duration:bogus;animation-iteration-count:5",
            "animation-duration:0.2s;animation-duration:2s, bogus;animation-iteration-count:5",
            "animation-duration:0.2s;animation-duration:-1s;animation-iteration-count:5",
        ] {
            assert_eq!(
                check(&format!("rect{{{decl}}} {reduced}")),
                vec!["flash risk: a cycle of 0.2 s repeats"],
                "{decl}"
            );
        }
    }
}
