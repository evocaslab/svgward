//! CSS read as tokens, as CSS Syntax Level 3 reads it: comments, strings, escapes, `url(...)` and functions. A pattern
//! over the raw text cannot tell a comment mark from the same two characters in a string.
//!
//! Allowlist inside a function that loads a resource: every string must be a `#id` and every nested function must be
//! listed, so a value that arrives by substitution (`var()`, `env()`, `attr()`, a custom function) is a finding.

use std::collections::HashSet;
use std::rc::Rc;

use crate::rules::{head, local_ref};
use crate::tree::Element;

/// Functions whose string arguments are URLs.
const LOADERS: [&str; 9] = [
    "url",
    "src",
    "image",
    "image-set",
    "-webkit-image-set",
    "-moz-image-set",
    "cross-fade",
    "-webkit-cross-fade",
    "-moz-image-rect",
];

/// What else may appear inside a loader: none of these can produce a URL.
const INERT: [&str; 22] = [
    "type",
    "calc",
    "min",
    "max",
    "clamp",
    "rgb",
    "rgba",
    "hsl",
    "hsla",
    "hwb",
    "lab",
    "lch",
    "oklab",
    "oklch",
    "color",
    "color-mix",
    "linear-gradient",
    "radial-gradient",
    "conic-gradient",
    "repeating-linear-gradient",
    "repeating-radial-gradient",
    "repeating-conic-gradient",
];

/// What one pass over a piece of CSS found.
pub struct Scan {
    /// The text with every closed comment dropped, line breaks normalised; escapes are kept.
    pub uncommented: String,
    /// The first thing that could load a resource from outside the file.
    pub fetch: Option<String>,
    /// The sheet or the declaration list cut into declarations.
    pub decls: Vec<Decl>,
    /// A line break or a tab stands in a string or after a backslash, where a space would mean something else.
    pub broken: bool,
}

/// One declaration, or the prelude of a rule when it names a reference.
#[derive(Debug, PartialEq, Eq)]
pub struct Decl {
    /// The property in lower case, escapes replaced; empty when it cannot be read.
    pub property: String,
    pub value: String,
    /// Every `#id` a loader names in it, escapes replaced.
    pub refs: Vec<String>,
    /// The elements it is for; every rule that cannot be read is for [`Target::Any`].
    pub targets: Rc<[Target]>,
}

/// One simple selector of the last part of a selector, its ASCII letters in lower case: the elements it takes are a
/// superset of those the selector takes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    Any,
    Id(String),
    Class(String),
    Tag(String),
}

impl Target {
    /// Every target that takes this element. Only ASCII white space ends a class name. A page without a doctype ignores
    /// the case of ASCII letters in a class or an id, and of no others.
    pub fn of(e: &Element) -> HashSet<Self> {
        let mut targets = HashSet::from([Self::Any, Self::Tag(e.local.to_ascii_lowercase())]);
        targets.extend(e.get("id").map(|id| Self::Id(id.to_ascii_lowercase())));
        let class = e.get("class").unwrap_or_default();
        targets.extend(class.split_ascii_whitespace().map(|name| Self::Class(name.to_ascii_lowercase())));
        targets
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Loader,
    /// `type("image/png")`: its string is a media type.
    MediaType,
    Plain,
}

/// An open `(`, `[`, `{` or function.
struct Block {
    closer: char,
    kind: Kind,
    name: String,
    /// The block of a rule: declarations and rules stand in it, for these elements.
    targets: Option<Rc<[Target]>>,
    /// Inside an at-rule that gives selectors another meaning (`@keyframes`): all of it is for every element.
    fixed: bool,
}

struct Reader {
    chars: Vec<char>,
    pos: usize,
    open: Vec<Block>,
    loaders: usize,
    /// Open blocks that are part of a value or a prelude, not of a rule.
    inner: usize,
    fetch: Option<String>,
    broken: bool,
    uncommented: String,
    /// Where the present declaration starts in `uncommented`, and the references it has so far.
    start: usize,
    refs: Vec<String>,
    decls: Vec<Decl>,
    /// The next declaration starts after the present token.
    cut: bool,
}

/// Selectors of one rule that are told apart; a longer list counts for every element.
const SELECTOR_LIMIT: usize = 256;

/// An at-rule that only adds a condition to the rules in it.
fn conditional(prelude: &str) -> bool {
    let name = prelude.strip_prefix('@').and_then(|at| at.split(|c: char| !is_name(c)).next());
    name.is_some_and(|name| {
        ["media", "supports", "layer", "container"].iter().any(|condition| name.eq_ignore_ascii_case(condition))
    })
}

/// The targets of a prelude; at-rules that only add a condition keep those around them.
fn targets(prelude: &str, around: &Rc<[Target]>) -> Rc<[Target]> {
    if conditional(prelude) {
        return Rc::clone(around);
    }
    let plain = |c: char| is_name(c) || is_space(c) || matches!(c, '.' | '#' | '*' | '>' | '+' | '~' | ',' | ':');
    if !prelude.chars().all(plain) || prelude.matches(',').count() >= SELECTOR_LIMIT {
        return Rc::new([Target::Any]);
    }
    prelude.split(',').map(target).collect()
}

fn target(selector: &str) -> Target {
    let mut parts = selector.split(|c: char| is_space(c) || matches!(c, '>' | '+' | '~'));
    let last = parts.rfind(|part| !part.is_empty()).unwrap_or_default();
    // A pseudo-class only takes fewer elements.
    let last = last.split(':').next().unwrap_or_default().to_ascii_lowercase();
    let after = |mark: char| {
        let (_, rest) = last.split_once(mark)?;
        Some(rest.split(['.', '#', '*']).next().unwrap_or_default().to_owned()).filter(|name| !name.is_empty())
    };
    let word =
        || if last.is_empty() || last.contains(['.', '#', '*']) { Target::Any } else { Target::Tag(last.clone()) };
    after('#').map(Target::Id).or_else(|| after('.').map(Target::Class)).unwrap_or_else(word)
}

/// The property a declaration names, escapes replaced, or an empty text.
fn property(text: &str) -> String {
    let mut reader = Reader::new(trim(text));
    let name = reader.name();
    if reader.pos == reader.chars.len() { name.to_ascii_lowercase() } else { String::new() }
}

/// `text` without the white space of CSS around it; any other space is part of a name.
fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

const fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n')
}

const fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || !c.is_ascii()
}

impl Reader {
    fn new(source: &str) -> Self {
        let source = source.replace("\r\n", "\n").replace(['\r', '\u{c}'], "\n").replace('\0', "\u{fffd}");
        Self {
            chars: source.chars().collect(),
            pos: 0,
            open: Vec::new(),
            loaders: 0,
            inner: 0,
            fetch: None,
            broken: false,
            uncommented: String::with_capacity(source.len()),
            start: 0,
            refs: Vec::new(),
            decls: Vec::new(),
            cut: false,
        }
    }

    /// The targets of the innermost rule.
    fn around(&self) -> Rc<[Target]> {
        self.open.last().and_then(|block| block.targets.clone()).unwrap_or_else(|| Rc::new([Target::Any]))
    }

    /// The declaration ends before the present token.
    fn end_declaration(&mut self) {
        let text = trim(self.uncommented.get(self.start..).unwrap_or_default());
        if !text.is_empty() {
            let (name, value) = text.split_once(':').unwrap_or(("", text));
            let decl = Decl {
                property: property(name),
                value: trim(value).to_owned(),
                refs: std::mem::take(&mut self.refs),
                targets: self.around(),
            };
            self.decls.push(decl);
        }
        self.cut = true;
    }

    /// A `{`: the block of a rule, unless it stands inside a value.
    fn open_rule(&mut self) {
        if self.inner > 0 {
            self.enter('}', Kind::Plain, String::new());
            return;
        }
        let prelude = trim(self.uncommented.get(self.start..).unwrap_or_default());
        let fixed =
            self.open.last().is_some_and(|block| block.fixed) || (prelude.starts_with('@') && !conditional(prelude));
        let targets = if fixed { Rc::new([Target::Any]) } else { targets(prelude, &self.around()) };
        if self.refs.is_empty() {
            self.cut = true;
        } else {
            self.end_declaration();
        }
        self.open.push(Block { closer: '}', kind: Kind::Plain, name: String::new(), targets: Some(targets), fixed });
    }

    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.pos + ahead).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek(0);
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn skip_spaces(&mut self) {
        while self.peek(0).is_some_and(is_space) {
            self.pos += 1;
        }
    }

    /// A backslash here starts an escape (a backslash before a line break does not).
    fn at_escape(&self) -> bool {
        self.peek(0) == Some('\\') && self.peek(1) != Some('\n')
    }

    /// The character of the escape whose backslash is already read.
    fn escape(&mut self) -> char {
        let Some(first) = self.next() else { return char::REPLACEMENT_CHARACTER };
        self.broken |= first == '\t';
        let Some(mut code) = first.to_digit(16) else { return first };
        for _ in 0..5 {
            let Some(digit) = self.peek(0).and_then(|c| c.to_digit(16)) else { break };
            code = code * 16 + digit;
            self.pos += 1;
        }
        if self.peek(0).is_some_and(is_space) {
            self.pos += 1;
        }
        char::from_u32(code).filter(|&c| c != '\0').unwrap_or(char::REPLACEMENT_CHARACTER)
    }

    fn name(&mut self) -> String {
        let mut name = String::new();
        loop {
            if self.at_escape() {
                self.pos += 1;
                name.push(self.escape());
            } else if let Some(c) = self.peek(0).filter(|&c| is_name(c)) {
                self.pos += 1;
                name.push(c);
            } else {
                return name;
            }
        }
    }

    /// The value of the string whose opening quote is already read; a line break ends a broken one.
    fn string(&mut self, quote: char) -> String {
        let mut value = String::new();
        while let Some(c) = self.peek(0) {
            if c == '\n' {
                self.broken = true;
                break;
            }
            self.pos += 1;
            if c == quote {
                break;
            }
            self.broken |= c == '\t';
            if c != '\\' {
                value.push(c);
            } else if self.peek(0) == Some('\n') {
                self.broken = true;
                self.pos += 1;
            } else if self.peek(0).is_some() {
                value.push(self.escape());
            }
        }
        value
    }

    /// The argument of an unquoted `url(`, and whether it is well formed.
    fn url(&mut self) -> (String, bool) {
        let mut value = String::new();
        let mut good = true;
        while let Some(c) = self.peek(0) {
            if self.at_escape() {
                self.pos += 1;
                value.push(self.escape());
                continue;
            }
            self.pos += 1;
            if c == ')' {
                break;
            }
            self.broken |= c == '\\';
            if is_space(c) && good {
                self.skip_spaces();
                good = matches!(self.peek(0), None | Some(')'));
                continue;
            }
            good = good
                && !matches!(c, '"' | '\'' | '(' | '\\' | '\u{0}'..='\u{8}' | '\u{b}' | '\u{e}'..='\u{1f}' | '\u{7f}');
            value.push(c);
        }
        (value, good)
    }

    /// Only the first problem is written: [`Self::loader`] reads every open block.
    fn found(&mut self, problem: impl FnOnce(&Self) -> String) {
        if self.fetch.is_none() {
            self.fetch = Some(problem(self));
        }
    }

    /// The name of the innermost open loader.
    fn loader(&self) -> &str {
        self.open.iter().rev().find(|b| matches!(b.kind, Kind::Loader)).map_or("", |b| b.name.as_str())
    }

    fn text(&mut self, value: &str) {
        let in_media_type = self.open.last().is_some_and(|b| matches!(b.kind, Kind::MediaType));
        if self.loaders == 0 || in_media_type {
            return;
        }
        if local_ref(value) {
            self.refs.push(value.to_owned());
        } else {
            self.found(|this| format!("{}({})", this.loader(), head(value, 60)));
        }
    }

    /// A function whose `(` is already read, or an unquoted `url(...)` as a whole.
    fn function(&mut self, name: &str) {
        let name = name.to_ascii_lowercase();
        if name == "url" {
            let start = self.pos;
            self.skip_spaces();
            if !matches!(self.peek(0), Some('"' | '\'')) {
                let (value, good) = self.url();
                if !good || !local_ref(&value) {
                    self.found(|_| format!("url({})", head(&value, 60)));
                } else {
                    self.refs.push(value);
                }
                return;
            }
            self.pos = start;
        }
        let kind = if LOADERS.contains(&name.as_str()) {
            Kind::Loader
        } else if name == "type" {
            Kind::MediaType
        } else {
            Kind::Plain
        };
        if self.loaders > 0 && !matches!(kind, Kind::Loader) && !INERT.contains(&name.as_str()) {
            self.found(|this| format!("{}() in {}()", head(&name, 60), this.loader()));
        }
        self.enter(')', kind, name);
    }

    fn enter(&mut self, closer: char, kind: Kind, name: String) {
        self.loaders += usize::from(matches!(kind, Kind::Loader));
        self.inner += 1;
        self.open.push(Block { closer, kind, name, targets: None, fixed: false });
    }

    /// Close the innermost block if `c` is its closer; any other closing bracket is plain text.
    fn leave(&mut self, c: char) {
        if c == '}' && self.inner == 0 {
            self.end_declaration();
        }
        if self.open.last().is_some_and(|b| b.closer == c)
            && let Some(block) = self.open.pop()
        {
            self.loaders -= usize::from(matches!(block.kind, Kind::Loader));
            self.inner -= usize::from(block.targets.is_none());
        }
    }

    /// Read one token; true when it was a closed comment.
    fn token(&mut self) -> bool {
        if self.peek(0) == Some('/') && self.peek(1) == Some('*') {
            self.pos += 2;
            while self.pos < self.chars.len() {
                if self.peek(0) == Some('*') && self.peek(1) == Some('/') {
                    self.pos += 2;
                    return true;
                }
                self.pos += 1;
            }
            return false; // never closed: keep it, so the patterns still see it
        }
        if self.at_escape() || self.peek(0).is_some_and(is_name) {
            let name = self.name();
            if self.peek(0) == Some('(') {
                self.pos += 1;
                self.function(&name);
            }
            return false;
        }
        match self.next() {
            Some(quote @ ('"' | '\'')) => {
                let value = self.string(quote);
                self.text(&value);
            }
            // A hash or an at-keyword: its name is not a function, even before a `(`.
            Some('#' | '@') => {
                self.name();
            }
            // `<!--` is one token, so the `--` does not join the name after it.
            Some('<') if self.chars[self.pos..].starts_with(&['!', '-', '-']) => self.pos += 3,
            Some('(') => self.enter(')', Kind::Plain, String::new()),
            Some('[') => self.enter(']', Kind::Plain, String::new()),
            Some('{') => self.open_rule(),
            Some(';') if self.inner == 0 => self.end_declaration(),
            Some('\\') => self.broken = true,
            Some(c @ (')' | ']' | '}')) => self.leave(c),
            _ => {}
        }
        false
    }
}

/// Read a style sheet, a declaration list or an attribute value.
pub fn scan(source: &str) -> Scan {
    let mut reader = Reader::new(source);
    while reader.pos < reader.chars.len() {
        let start = reader.pos;
        if !reader.token() {
            reader.uncommented.extend(&reader.chars[start..reader.pos]);
        }
        if std::mem::take(&mut reader.cut) {
            reader.start = reader.uncommented.len();
        }
    }
    reader.end_declaration();
    Scan { uncommented: reader.uncommented, fetch: reader.fetch, decls: reader.decls, broken: reader.broken }
}

#[cfg(test)]
mod tests {
    use super::{Target, scan};

    fn fetch(css: &str) -> Option<String> {
        scan(css).fetch
    }

    #[test]
    fn a_hex_escape_ends_with_one_line_break_of_any_kind() {
        for space in ["", " ", "\t", "\n", "\r", "\r\n", "\u{c}"] {
            let css = format!("\\75{space}rl(https://e/x)");
            assert_eq!(fetch(&css).as_deref(), Some("url(https://e/x)"), "{css:?}");
        }
        assert_eq!(fetch("\\75\n\nrl(https://e/x)"), None);
    }

    #[test]
    fn comment_marks_in_strings_and_urls_are_text() {
        for css in ["'/*' url(https://e/x) '*/'", "url(#/*) url(https://e/x)", "\\'/* */url(https://e/x)"] {
            assert!(fetch(css).is_some(), "{css}");
        }
        assert_eq!(scan("a/* b */c '/* d */'").uncommented, "ac '/* d */'");
        assert_eq!(fetch("/* url(https://e/x) */ \"url(https://e/x)\""), None);
    }

    #[test]
    fn loaders_take_only_local_strings() {
        assert_eq!(fetch("image-set('#a' type('image/png') 1x)"), None);
        assert_eq!(fetch("image-set('x' 1x)").as_deref(), Some("image-set(x)"));
        assert_eq!(fetch("image-set([ ('x') ])").as_deref(), Some("image-set(x)"));
        assert_eq!(fetch("image-set(var(--a))").as_deref(), Some("var() in image-set()"));
        assert_eq!(fetch("image-set(url(#a)) 'x'"), None);
        assert_eq!(fetch("url( #a b)").as_deref(), Some("url(#ab)"));
        assert_eq!(fetch("<!--url(x)").as_deref(), Some("url(x)"));
    }

    #[test]
    fn a_reference_is_read_with_its_property_and_its_rule() {
        let sheet = "a.b > .C:hover, #i.x { fi\\6cl: url(#p); --v: {x;y} url(#q) } @media (x) { g { mask: url(#r) } }\
                     @keyframes k { to { fill: url(#s) } } [a] b { fill: url(#t) } url(#u) { } .d { .e { fill: url(#v)";
        let found: Vec<_> = scan(sheet)
            .decls
            .into_iter()
            .filter_map(|d| Some((d.refs.first()?.clone(), d.property, d.targets.to_vec())))
            .collect();
        let class = |name: &str| Target::Class(name.to_owned());
        let expected = [
            ("#p", "fill", vec![class("c"), Target::Id("i".to_owned())]),
            ("#q", "", vec![class("c"), Target::Id("i".to_owned())]),
            ("#r", "mask", vec![Target::Tag("g".to_owned())]),
            ("#s", "fill", vec![Target::Any]),
            ("#t", "fill", vec![Target::Any]),
            ("#u", "", vec![Target::Any]),
            ("#v", "fill", vec![class("e")]),
        ];
        assert_eq!(found, expected.map(|(id, property, targets)| (id.to_owned(), property.to_owned(), targets)));
    }

    #[test]
    fn deep_and_unbalanced_input_is_read_to_the_end() {
        let css = "(".repeat(100_000) + "'x')]}" + "url(x)";
        assert_eq!(fetch(&css).as_deref(), Some("url(x)"));
    }
}
