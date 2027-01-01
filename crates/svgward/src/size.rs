//! The canvas a file asks for: the largest width or height its root gets from its attributes, its style, a sheet or an
//! animation, in px. Relative units and functions are worked out with usual values; what cannot be read counts as
//! endless. Not read: `zoom`, `scale`, `aspect-ratio`, a font size other than 16 px.

use std::collections::HashMap;

use crate::css::{self, Decl, Target};
use crate::tree::{Element, Node};

/// Nested brackets and `var()`s that are followed.
const DEPTH: usize = 32;
/// Parts of all values together that are read before the rest counts as endless.
const STEPS: usize = 100_000;

const PROPERTIES: [&str; 8] =
    ["width", "height", "min-width", "min-height", "inline-size", "block-size", "min-inline-size", "min-block-size"];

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
            let lost = (divide && self.spreads != spreads) || ((total < 0.0 || factor < 0.0) && self.spreads != start);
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
            ("" | "calc" | "-webkit-calc" | "-moz-calc", [value]) => *value,
            ("min", _) => args.iter().copied().fold(f64::INFINITY, f64::min),
            ("max" | "fit-content", _) => largest,
            ("clamp", [low, value, high]) => value.min(*high).max(*low),
            _ => f64::INFINITY,
        })
    }

    /// The largest value of a `var()` whose bracket is already open: any the file sets, or the fallback; 0 for one
    /// that only a page could set; endless when one of several is negative. The text is put in as it is, so more
    /// than one part cannot be told. Different values count in `spreads`.
    fn variable(&mut self, text: &mut &str, depth: usize) -> f64 {
        *text = text.trim_start();
        let (name, rest) = text.split_at(name_len(text));
        *text = rest.trim_start();
        let mut values = Vec::new();
        if let Some(fallback) = text.strip_prefix(',') {
            *text = fallback;
            values.extend(self.factor(text, depth + 1));
        }
        for value in self.custom.get(name.to_ascii_lowercase().as_str()).into_iter().flatten() {
            self.steps = self.steps.saturating_add(1 + value.len() / 16);
            if self.steps > STEPS {
                *text = "";
                return f64::INFINITY;
            }
            let mut rest = *value;
            let size = self.factor(&mut rest, depth + 1);
            let word = size.is_none() && !value.contains(|c: char| c.is_ascii_digit());
            let whole = size.is_some() && rest.trim().is_empty();
            values.push(if whole || word { size.unwrap_or_default() } else { f64::INFINITY });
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
    if rest.contains('\\') && rest.is_empty() {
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

/// What the file sets that may reach the root.
#[derive(Default)]
struct Found {
    decls: Vec<Decl>,
    /// Values of an animated width or height.
    animated: Vec<String>,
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
            let values = ["from", "to", "by", "values"].iter().filter_map(|part| e.get(part));
            found.animated.extend(values.flat_map(|v| v.split(';')).map(str::to_owned));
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
    let sheets = found.decls.iter().filter(|decl| PROPERTIES.contains(&decl.property.as_str()));
    let own = Target::of(root);
    let takes_root = |decl: &Decl| decl.targets.iter().any(|target| own.contains(target));
    let sheets = sheets.filter(|decl| found.classes_change || takes_root(decl));
    let styles = style.iter().filter(|decl| PROPERTIES.contains(&decl.property.as_str()));
    let attributes = ["width", "height"].iter().filter_map(|name| root.get(name));
    let values = sheets.chain(styles).map(|decl| decl.value.as_str()).chain(attributes);
    let mut math = Math { custom: &custom, steps: 0, spreads: 0 };
    values.chain(found.animated.iter().map(String::as_str)).map(|value| px(value, &mut math)).fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::{Custom, Math, px};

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
}
