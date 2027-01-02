//! The canvas a file asks for: the largest width or height its root gets from its attributes, its style, a sheet or an
//! animation, in px. Relative units and functions are worked out with usual values; what cannot be read counts as
//! endless, and so does an animation that adds to a size: the sum is not worked out. A size that can change under a
//! CSS easing that overshoots counts as endless too: how far it goes is not worked out. Not read: `zoom`, `scale`,
//! `aspect-ratio`, a font size other than 16 px.

use std::collections::HashMap;

use crate::css::{self, Decl, Target};
use crate::tree::{Element, Node};

/// Nested brackets and `var()`s that are followed.
const DEPTH: usize = 32;
/// Parts of all values together that are read before the rest counts as endless.
const STEPS: usize = 100_000;

const PROPERTIES: [&str; 8] =
    ["width", "height", "min-width", "min-height", "inline-size", "block-size", "min-inline-size", "min-block-size"];

/// Words that are no length: a `var()` that stands for one counts as nothing.
const NO_LENGTH: [&str; 11] = [
    "",
    "auto",
    "none",
    "inherit",
    "initial",
    "unset",
    "revert",
    "revert-layer",
    "min-content",
    "max-content",
    "fit-content",
];

fn strip_important(value: &str) -> &str {
    match value.rsplit_once('!') {
        Some((before, flag)) if flag.trim().eq_ignore_ascii_case("important") => before.trim_end(),
        _ => value,
    }
}

fn no_length(value: &str) -> bool {
    let word = value.split('!').next().unwrap_or_default().trim().to_ascii_lowercase();
    NO_LENGTH.contains(&word.as_str())
}

/// Every value a custom property gets in the file.
type Custom<'a> = HashMap<&'a str, Vec<&'a str>>;

/// Reads values as CSS math; `steps` counts over all of them.
struct Math<'a> {
    custom: &'a Custom<'a>,
    steps: usize,
    /// `var()`s read so far that may stand for different values: only the largest is kept, so one that is taken away,
    /// divides or meets a negative cannot be told.
    spreads: usize,
}

/// One unit in px: 16 px for `em`, 8 for `ex`, and a container of 1000 px for `%` and the viewport units.
fn unit_px(unit: &str) -> f64 {
    match unit.to_ascii_lowercase().as_str() {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" | "em" | "rem" | "ic" | "lh" | "rlh" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "q" => 96.0 / 101.6,
        "ex" | "ch" | "cap" => 8.0,
        // `%`, `vw`, `dvh`, ... and what a later CSS adds.
        _ => 10.0,
    }
}

/// The length of the number at the start of `text`, 0 when there is none.
fn number_len(text: &str) -> usize {
    let digits = |from: usize| text.bytes().skip(from).take_while(u8::is_ascii_digit).count();
    let sign = usize::from(text.starts_with(['+', '-']));
    let whole = digits(sign);
    let mut end = sign + whole;
    let mut fraction = 0;
    if text.as_bytes().get(end) == Some(&b'.') {
        fraction = digits(end + 1);
        end += 1 + fraction;
    }
    if whole + fraction == 0 {
        return 0;
    }
    if matches!(text.as_bytes().get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(text.as_bytes().get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(end + 1 + sign);
        if exponent > 0 {
            end += 1 + sign + exponent;
        }
    }
    end
}

fn name_len(text: &str) -> usize {
    text.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii())).unwrap_or(text.len())
}

/// Not a number stands for a value that cannot be told, which is endless; so is minus endless, which is what taking
/// such a value away leaves.
const fn known(value: f64) -> f64 {
    if value.is_finite() { value } else { f64::INFINITY }
}

impl Math<'_> {
    /// `a + b - c`; `None` for what is not a length.
    fn sum(&mut self, text: &mut &str, depth: usize) -> Option<f64> {
        let mut total = self.product(text, depth)?;
        loop {
            *text = text.trim_start();
            let sign: f64 = match text.chars().next() {
                Some('+') => 1.0,
                Some('-') => -1.0,
                _ => return Some(total),
            };
            *text = &text[1..];
            let spreads = self.spreads;
            let term = self.product(text, depth)?;
            let lost = sign < 0.0 && self.spreads != spreads;
            total = if lost { f64::INFINITY } else { known(sign.mul_add(term, total)) };
        }
    }

    fn product(&mut self, text: &mut &str, depth: usize) -> Option<f64> {
        let start = self.spreads;
        let mut total = self.factor(text, depth)?;
        loop {
            *text = text.trim_start();
            let divide = match text.chars().next() {
                Some('*') => false,
                Some('/') => true,
                _ => return Some(total),
            };
            *text = &text[1..];
            let spreads = self.spreads;
            let factor = self.factor(text, depth)?;
            // Dividing by what is endless gives 0, which would hide that it cannot be told.
            let lost = (divide && (self.spreads != spreads || !factor.is_finite()))
                || ((total < 0.0 || factor < 0.0) && self.spreads != start);
            total = if lost { f64::INFINITY } else { known(if divide { total / factor } else { total * factor }) };
        }
    }

    fn factor(&mut self, text: &mut &str, depth: usize) -> Option<f64> {
        self.steps += 1;
        if self.steps > STEPS || depth > DEPTH {
            *text = "";
            return Some(f64::INFINITY);
        }
        *text = text.trim_start();
        let (number, rest) = text.split_at(number_len(text));
        if !number.is_empty() {
            let unit = if rest.starts_with('%') { 1 } else { name_len(rest) };
            let (unit, rest) = rest.split_at(unit);
            *text = rest;
            return Some(known(number.parse::<f64>().unwrap_or(f64::INFINITY) * unit_px(unit)));
        }
        let (name, rest) = text.split_at(name_len(text));
        let Some(inside) = rest.strip_prefix('(') else {
            *text = rest;
            return None; // `auto` and other words
        };
        *text = inside;
        let name = name.to_ascii_lowercase();
        if name == "var" || name == "env" {
            return Some(self.variable(text, depth));
        }
        let mut args = Vec::new();
        loop {
            args.push(self.sum(text, depth + 1)?);
            *text = text.trim_start();
            let Some(next) = text.strip_prefix(',') else { break };
            *text = next;
        }
        *text = text.strip_prefix(')').unwrap_or(text);
        let largest = args.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Some(match (name.as_str(), args.as_slice()) {
            // `min` and `clamp` would drop it, and what stays can then be taken away.
            _ if args.iter().any(|arg| !arg.is_finite()) => f64::INFINITY,
            ("" | "calc" | "-webkit-calc" | "-moz-calc", [value]) => *value,
            ("min", _) => args.iter().copied().fold(f64::INFINITY, f64::min),
            ("max" | "fit-content", _) => largest,
            ("clamp", [low, value, high]) => value.min(*high).max(*low),
            _ => f64::INFINITY,
        })
    }

    /// The largest value of a `var()` whose bracket is already open: any the file sets, or the fallback; 0 for one
    /// that only a page could set; endless when one of several is negative or cannot be read. The text is put in as
    /// it is, so more than one part cannot be told. Different values count in `spreads`.
    fn variable(&mut self, text: &mut &str, depth: usize) -> f64 {
        *text = text.trim_start();
        let (name, rest) = text.split_at(name_len(text));
        *text = rest.trim_start();
        let mut values = Vec::new();
        if let Some(fallback) = text.strip_prefix(',') {
            *text = fallback;
            let size = self.factor(text, depth + 1);
            let rest = text.trim_start();
            let whole = rest.is_empty() || rest.starts_with(')');
            match size {
                Some(size) if whole => values.push(size),
                None if whole && no_length(&fallback[..fallback.len() - text.len()]) => {}
                _ => values.push(f64::INFINITY),
            }
        }
        for value in self.custom.get(name.to_ascii_lowercase().as_str()).into_iter().flatten() {
            self.steps = self.steps.saturating_add(1 + value.len() / 16);
            if self.steps > STEPS {
                *text = "";
                return f64::INFINITY;
            }
            let mut rest = strip_important(value);
            let size = self.factor(&mut rest, depth + 1);
            values.push(match size {
                Some(size) if rest.trim().is_empty() => size,
                None if no_length(value) => 0.0,
                _ => f64::INFINITY,
            });
        }
        *text = text.trim_start();
        *text = text.strip_prefix(')').unwrap_or(text);
        let Some(largest) = values.iter().copied().reduce(f64::max) else { return 0.0 };
        let smallest = values.iter().copied().fold(largest, f64::min);
        self.spreads += usize::from(smallest < largest);
        // A negative value makes a difference larger, and which of several a browser takes cannot be told.
        if smallest < 0.0 && smallest < largest { f64::INFINITY } else { largest }
    }
}

/// A width or height in px; 0 when it is not a length.
fn px(value: &str, math: &mut Math<'_>) -> f64 {
    let mut rest = value.split('!').next().unwrap_or_default().trim();
    if rest.contains('\\') {
        return f64::INFINITY; // an escape could spell any function
    }
    let functions = rest.contains('(');
    let size = math.sum(&mut rest, 0);
    match size {
        Some(size) if rest.trim().is_empty() => size,
        // An unknown function may take what is not a length.
        _ if functions => f64::INFINITY,
        _ => 0.0,
    }
}

/// An `animation-composition` other than `replace`: keyframe values then come on top of the size below. What cannot
/// be read, as a `var()`, counts too.
fn composes(decl: &Decl) -> bool {
    let value = decl.value.split('!').next().unwrap_or_default();
    let replaces = |item: &str| {
        let item = item.trim().to_ascii_lowercase();
        ["replace", "initial", "inherit", "unset", "revert", "revert-layer"].contains(&item.as_str())
    };
    decl.property.ends_with("animation-composition") && !value.split(',').all(replaces)
}

/// An output of an easing that stays between the two values it eases.
fn between(number: &str) -> bool {
    number.trim().parse::<f64>().is_ok_and(|n| (0.0..=1.0).contains(&n))
}

/// The input position of a `linear()` stop.
fn position(token: &str) -> Option<f64> {
    token.strip_suffix('%')?.parse().ok()
}

/// A `linear()` with an output outside 0..1, or whose points stop short of an end and so are drawn on past it.
fn linear_overshoots(inside: &str) -> bool {
    let stops: Vec<Vec<&str>> = inside.split(',').map(|stop| stop.split_ascii_whitespace().collect()).collect();
    let unread = stops.iter().flatten().any(|word| position(word).is_none() && !between(word));
    let first = stops.first().and_then(|stop| stop.iter().find_map(|word| position(word)));
    let last = stops.last().and_then(|stop| stop.iter().rev().find_map(|word| position(word)));
    unread || first.is_some_and(|at| at > 0.0) || last.is_some_and(|at| at < 100.0)
}

/// An easing that can carry a value past its keyframes: a `cubic-bezier()` with a y outside 0..1, or such a
/// `linear()`. Arguments that cannot be read, as a `var()` or an escape, count too. SMIL `keySplines` are limited to
/// 0..1, and a browser drops an animation with others.
fn overshoots(decl: &Decl) -> bool {
    let property = decl.property.as_str();
    let timed = property.starts_with("--")
        || property == "initial-value"
        || ["animation", "transition", "timing-function"].iter().any(|end| property.ends_with(end));
    if !timed {
        return false;
    }
    let value = decl.value.to_ascii_lowercase();
    if value.contains('\\') {
        return !value.contains(['"', '\'']); // an escape could spell a function; no easing holds a string
    }
    arguments(&value, "cubic-bezier(").any(
        |args| !matches!(args.split(',').collect::<Vec<_>>().as_slice(), [_, y1, _, y2] if between(y1) && between(y2)),
    ) || arguments(&value, "linear(").any(linear_overshoots)
}

/// What stands in the brackets of each use of a function, up to the first `)`.
fn arguments<'a>(value: &'a str, function: &'static str) -> impl Iterator<Item = &'a str> {
    value.split(function).skip(1).map(|rest| rest.split(')').next().unwrap_or_default())
}

/// An animation that may add to what is below it, or to its own last round. `by` without `to` does so by itself.
fn adds_up(e: &Element) -> bool {
    let sum = |name| e.get(name).is_some_and(|value| value.trim().eq_ignore_ascii_case("sum"));
    e.get("by").is_some() || sum("additive") || sum("accumulate")
}

/// What the file sets that may reach the root.
#[derive(Default)]
struct Found {
    decls: Vec<Decl>,
    /// Values of an animated width or height.
    animated: Vec<String>,
    /// An animation adds to a width or height.
    added: bool,
    /// An animation changes a class, so any selector may take the root.
    classes_change: bool,
}

fn collect(e: &Element, root_child: bool, found: &mut Found) {
    if e.local == "style" {
        found.decls.extend(css::scan(&e.own_text()).decls);
    }
    let name = e.get("attributeName").map(|name| name.trim().to_ascii_lowercase());
    if let Some(name) = name {
        found.classes_change |= name == "class" || name == "id";
        // One with a link may name the root, whatever its place.
        if PROPERTIES.contains(&name.as_str()) && (root_child || e.attrs.iter().any(|a| a.local == "href")) {
            found.added |= adds_up(e);
            found.animated.extend(["from", "to"].iter().filter_map(|part| e.get(part)).map(str::to_owned));
            found.animated.extend(e.get("values").into_iter().flat_map(|v| v.split(';')).map(str::to_owned));
        }
    }
    for child in &e.children {
        if let Node::Element(child) = child {
            collect(child, false, found);
        }
    }
}

/// The largest width or height of the root in px.
pub fn largest(root: &Element) -> f64 {
    let mut found = Found::default();
    for child in &root.children {
        if let Node::Element(child) = child {
            collect(child, true, &mut found);
        }
    }
    let style = css::scan(root.get("style").unwrap_or_default()).decls;
    let mut custom = Custom::new();
    for decl in style.iter().chain(&found.decls).filter(|decl| decl.property.starts_with("--")) {
        custom.entry(&decl.property).or_default().push(&decl.value);
    }
    let own = Target::of(root);
    let takes_root = |decl: &Decl| decl.targets.iter().any(|target| own.contains(target));
    let reaches_root = |decl: &Decl| found.classes_change || takes_root(decl);
    // Keyframes are not told from other rules: any size in a sheet may be one the root adds.
    let sized = found.decls.iter().any(|decl| PROPERTIES.contains(&decl.property.as_str()));
    let composed = style.iter().any(composes) || found.decls.iter().any(|decl| composes(decl) && reaches_root(decl));
    // A size that can change: an easing may carry it past both ends of the change.
    let substituted = style
        .iter()
        .filter(|decl| PROPERTIES.contains(&decl.property.as_str()))
        .map(|decl| decl.value.as_str())
        .chain(["width", "height"].iter().filter_map(|name| root.get(name)))
        .any(|value| value.to_ascii_lowercase().contains("var("));
    let resized = !found.animated.is_empty()
        || substituted
        || found.decls.iter().any(|decl| PROPERTIES.contains(&decl.property.as_str()) && reaches_root(decl));
    let eased = style.iter().any(overshoots) || found.decls.iter().any(|decl| overshoots(decl) && reaches_root(decl));
    if found.added || (sized && composed) || (resized && eased) {
        return f64::INFINITY;
    }
    let sheets = found.decls.iter().filter(|decl| PROPERTIES.contains(&decl.property.as_str()));
    let sheets = sheets.filter(|decl| reaches_root(decl));
    let styles = style.iter().filter(|decl| PROPERTIES.contains(&decl.property.as_str()));
    let attributes = ["width", "height"].iter().filter_map(|name| root.get(name));
    let values = sheets.chain(styles).map(|decl| decl.value.as_str()).chain(attributes);
    let mut math = Math { custom: &custom, steps: 0, spreads: 0 };
    values.chain(found.animated.iter().map(String::as_str)).map(|value| px(value, &mut math)).fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::{Custom, Math, px};

    fn read(value: &str, custom: &Custom<'_>) -> f64 {
        px(value, &mut Math { custom, steps: 0, spreads: 0 })
    }

    #[test]
    fn an_unreadable_value_without_digits_is_endless() {
        for unread in ["pi", "e", "infinity", "-infinity", "NaN", "calc(infinity)", "(pi)", r"\var(--big)", "red"] {
            let custom = Custom::from([("--u", vec![unread])]);
            for value in ["var(--u)", "calc(var(--u) * 1px)", "var(--none, var(--u))"] {
                assert!(read(value, &custom).is_infinite(), "{unread} in {value}");
            }
        }
        // The same words as a fallback, and a fallback that is more than one part.
        for value in [
            "var(--none, pi)",
            "calc(var(--none, infinity) * 1px)",
            "calc(var(--none, calc(pi)) * 1px)",
            "var(--none, pi, 1px)",
            "calc(0 * var(--none, 1px + 99999px))",
            "calc(99999px - var(--a, 1px - 99999px))",
        ] {
            assert!(read(value, &Custom::from([("--a", vec!["5px"])])).is_infinite(), "{value}");
        }
    }

    #[test]
    fn a_keyword_that_is_no_length_counts_as_nothing() {
        for word in [
            "",
            "auto",
            "NONE",
            "inherit",
            "initial",
            "unset",
            "revert",
            "revert-layer",
            "min-content",
            "max-content",
            "fit-content",
            "auto !important",
        ] {
            let custom = Custom::from([("--w", vec![word])]);
            for value in ["var(--w)", "var(--none, var(--w))"] {
                assert!(read(value, &custom).abs() < 1e-9, "{word:?} in {value}");
            }
        }
        for value in ["var(--none,)", "var(--none, auto)", "var(--none, auto", "var(--none , none )"] {
            assert!(read(value, &Custom::new()).abs() < 1e-9, "{value}");
        }
    }

    #[test]
    fn an_endless_value_is_never_made_finite() {
        let custom = Custom::from([("--u", vec!["sqrt(1)"])]);
        for value in [
            "calc(100000px / sqrt(1))",
            "calc(100000px / var(--u))",
            "calc(0px / sqrt(1))",
            "calc(100000px / -1e999)",
            "calc(100000px / (1e200 * 1e200))",
            "calc(100000px / max(1px, sqrt(1)))",
            "calc(sqrt(1) * 0)",
            "calc(0 * sqrt(1))",
            "calc(sqrt(1) * -1)",
            "calc(sqrt(1) / 0)",
            "calc(sqrt(1) / sqrt(1))",
            "calc(99999px - sqrt(1))",
            "calc(sqrt(1) - sqrt(1))",
            "calc(-1 * sqrt(1) + 99999px)",
            "min(5px, sqrt(1))",
            "min(sqrt(1), 5px)",
            "calc(99999px - min(99999px, sqrt(1)))",
            "max(sqrt(1), 5px)",
            "calc(0 * max(5px, sqrt(1)))",
            "clamp(0px, sqrt(1), 5px)",
            "clamp(0px, 5px, sqrt(1))",
            "clamp(sqrt(1), 5px, 9px)",
            "calc(99999px - clamp(0px, 99999px, sqrt(1)))",
            "calc(99999px * 0 + min(var(--u), 1px))",
        ] {
            assert!(read(value, &custom).is_infinite(), "{value}");
        }
    }

    #[test]
    fn lengths_and_functions_are_worked_out() {
        let custom = Custom::from([
            ("--a", vec!["2px", "calc(var(--b) * 3)"]),
            ("--b", vec!["10px"]),
            ("--c", vec!["var(--c)"]),
            ("--d", vec!["9px - 9px"]),
            ("--e", vec!["1px", "99999px"]),
        ]);
        for (value, size) in [
            (" 100.5px ", 100.5),
            ("1.2.3", 0.0),
            (".", 0.0),
            ("1e2", 100.0),
            ("2em", 32.0),
            ("calc(100% - 2 * (20px + 5px))", 950.0),
            ("calc(3px - -1px)", 4.0),
            ("clamp(1px, 50vw, 90px)", 90.0),
            ("min(7px,5px) !important", 5.0),
            ("var(--a, 1px)", 30.0),
            ("var(--none)", 0.0),
            ("calc(var(--d) * 9)", f64::INFINITY),
            ("var(--c)", f64::INFINITY),
            ("calc(100px - var(--c))", f64::INFINITY),
            ("calc(1px + -1 * var(--c))", f64::INFINITY),
            ("calc(1px / 0)", f64::INFINITY),
            ("rem(9px, 2px)", f64::INFINITY),
            // Several values: any may be the one, so what they are taken from cannot be told.
            ("var(--e)", 99999.0),
            ("calc(var(--e) * 2 - 1px)", 199_997.0),
            ("calc(var(--e) / 3)", 33333.0),
            ("calc(100px - var(--b))", 90.0),
            ("calc(99999px - var(--e))", f64::INFINITY),
            ("calc(99999px - max(var(--e), 1px) * 1)", f64::INFINITY),
            ("calc(99999px / var(--e))", f64::INFINITY),
            ("calc(var(--e) * -1)", f64::INFINITY),
            ("calc(-1px * var(--e))", f64::INFINITY),
            ("calc(var(--e) / -1)", f64::INFINITY),
        ] {
            let got = px(value, &mut Math { custom: &custom, steps: 0, spreads: 0 });
            assert!((got - size).abs() < 1e-9 || got.to_bits() == size.to_bits(), "{value}: {got}");
        }
    }

    #[test]
    fn important_in_a_custom_property_is_removed() {
        let custom = Custom::from([("--w", vec!["100px !important"])]);
        let got = read("var(--w)", &custom);
        assert!((got - 100.0).abs() < 1e-9, "{got}");
        let bad = Custom::from([("--w", vec!["100px !invalid"])]);
        assert!(read("var(--w)", &bad).is_infinite());
    }

    #[test]
    fn from_and_to_are_not_split_at_semicolons() {
        let small = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"100\">\
                     <animate attributeName=\"width\" from=\"10px;99999px\" to=\"20px;99999px\"/></svg>";
        let doc = crate::tree::parse(small).unwrap();
        let got = super::largest(&doc.root);
        assert!((got - 100.0).abs() < 1e-9, "{got}");
        let list = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"100\">\
                    <animate attributeName=\"width\" values=\"10px;99999px\"/></svg>";
        let doc = crate::tree::parse(list).unwrap();
        assert!((super::largest(&doc.root) - 99999.0).abs() < 1e-9);
    }
}
