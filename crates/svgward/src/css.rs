//! CSS read as tokens, as CSS Syntax Level 3 reads it: comments, strings, escapes, `url(...)` and functions. A pattern
//! over the raw text cannot tell a comment mark from the same two characters in a string.
//!
//! Allowlist inside a function that loads a resource: every string must be a `#id` and every nested function must be
//! listed, so a value that arrives by substitution (`var()`, `env()`, `attr()`, a custom function) is a finding.

use crate::rules::{head, local_ref};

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
    /// Every `#id` a loader names, escapes replaced.
    pub refs: Vec<String>,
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
}

struct Reader {
    chars: Vec<char>,
    pos: usize,
    open: Vec<Block>,
    loaders: usize,
    fetch: Option<String>,
    refs: Vec<String>,
}

const fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n')
}

const fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || !c.is_ascii()
}

impl Reader {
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
                break;
            }
            self.pos += 1;
            if c == quote {
                break;
            }
            if c != '\\' {
                value.push(c);
            } else if self.peek(0) == Some('\n') {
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

    fn found(&mut self, problem: impl FnOnce() -> String) {
        if self.fetch.is_none() {
            self.fetch = Some(problem());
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
            let problem = format!("{}({})", self.loader(), head(value, 60));
            self.found(|| problem);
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
                    self.found(|| format!("url({})", head(&value, 60)));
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
            let problem = format!("{}() in {}()", head(&name, 60), self.loader());
            self.found(|| problem);
        }
        self.enter(')', kind, name);
    }

    fn enter(&mut self, closer: char, kind: Kind, name: String) {
        self.loaders += usize::from(matches!(kind, Kind::Loader));
        self.open.push(Block { closer, kind, name });
    }

    /// Close the innermost block if `c` is its closer; any other closing bracket is plain text.
    fn leave(&mut self, c: char) {
        if self.open.last().is_some_and(|b| b.closer == c)
            && let Some(block) = self.open.pop()
        {
            self.loaders -= usize::from(matches!(block.kind, Kind::Loader));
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
            Some('{') => self.enter('}', Kind::Plain, String::new()),
            Some(c @ (')' | ']' | '}')) => self.leave(c),
            _ => {}
        }
        false
    }
}

/// Read a style sheet, a declaration list or an attribute value.
pub fn scan(source: &str) -> Scan {
    let chars = source.replace("\r\n", "\n").replace(['\r', '\u{c}'], "\n").replace('\0', "\u{fffd}").chars().collect();
    let mut reader = Reader { chars, pos: 0, open: Vec::new(), loaders: 0, fetch: None, refs: Vec::new() };
    let mut uncommented = String::with_capacity(source.len());
    while reader.pos < reader.chars.len() {
        let start = reader.pos;
        if !reader.token() {
            uncommented.extend(&reader.chars[start..reader.pos]);
        }
    }
    Scan { uncommented, fetch: reader.fetch, refs: reader.refs }
}

#[cfg(test)]
mod tests {
    use super::scan;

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
    fn deep_and_unbalanced_input_is_read_to_the_end() {
        let css = "(".repeat(100_000) + "'x')]}" + "url(x)";
        assert_eq!(fetch(&css).as_deref(), Some("url(x)"));
    }
}
