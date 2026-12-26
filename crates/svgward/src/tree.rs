//! An owned, editable XML tree and its serialisation, byte for byte as Python's `xml.etree.ElementTree.tostring`
//! wrote it, so the Rust `fix` writes the same files as the Python one did.
//!
//! What the `ElementTree` model implies, kept here on purpose:
//! - Processing instructions are dropped and the text around them joins; comments inside the root stay, comments
//!   outside it are dropped.
//! - Text after an element (its "tail") goes with the element: removing the element removes that text.
//! - Namespace declarations are written once, on the root, sorted by prefix: the SVG namespace as the default, `xlink`
//!   for `XLink`, never one for `xml`; an empty element is written `<x />`.
//!
//! roxmltree 0.21 refuses a DOCTYPE unless `allow_dtd` is set; it is set because entity declarations are refused before
//! parsing (`rules::has_entity`), so only a plain DOCTYPE reaches the parser.

use std::collections::HashMap;

use crate::Refused;
use crate::rules::{SVG, XLINK, XML};

/// Deeper nesting is refused: Python's recursion stopped near 500 levels with a crash, Rust would overflow its stack.
pub const DEPTH_LIMIT: usize = 512;

/// One attribute: namespace (empty for none), local name, value.
#[derive(Debug, Clone, Default)]
pub struct Attr {
    pub ns: String,
    pub local: String,
    pub value: String,
    /// The value as HTML reads it, when that differs: a raw line break or tab is a space only in XML.
    pub html: Option<String>,
    /// The prefix the name is written with.
    pub prefix: String,
}

/// A child of an element.
#[derive(Debug, Clone)]
pub enum Node {
    Element(Element),
    Text(String),
    Comment(String),
}

/// An element: namespace (empty for none), local name, attributes in document order, children.
#[derive(Debug, Clone)]
pub struct Element {
    pub ns: String,
    pub local: String,
    pub attrs: Vec<Attr>,
    pub children: Vec<Node>,
    /// The prefix the tag is written with, which HTML reads as part of the name.
    pub prefix: String,
}

impl Element {
    /// The value of a no-namespace attribute.
    pub fn get(&self, local: &str) -> Option<&str> {
        self.get_ns("", local)
    }

    /// The value of an attribute in a namespace.
    pub fn get_ns(&self, ns: &str, local: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.ns == ns && a.local == local).map(|a| a.value.as_str())
    }

    /// Every text child joined, as a browser reads the sheet of a `<style>`: comments do not split it.
    pub fn own_text(&self) -> String {
        self.children
            .iter()
            .filter_map(|child| match child {
                Node::Text(t) => Some(t.as_str()),
                Node::Element(_) | Node::Comment(_) => None,
            })
            .collect()
    }

    /// Remove the child element at `index` and the text right after it (its tail).
    pub fn remove_child(&mut self, index: usize) {
        self.children.remove(index);
        if matches!(self.children.get(index), Some(Node::Text(_))) {
            self.children.remove(index);
        }
    }

    /// The tag in Clark notation, `{ns}local`, as Python printed it.
    pub fn clark(&self) -> String {
        if self.ns.is_empty() { self.local.clone() } else { format!("{{{}}}{}", self.ns, self.local) }
    }
}

/// A parsed file: the root element, and what the tree does not keep.
pub struct Parsed {
    pub root: Element,
    /// The comments before and after the root.
    pub outer_comments: Vec<String>,
}

/// Parse the text into the root element; refuse what does not parse or nests too deep.
pub fn parse(text: &str) -> Result<Parsed, Refused> {
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..roxmltree::ParsingOptions::default() };
    let doc = roxmltree::Document::parse_with_options(text, options)
        .map_err(|err| Refused(format!("does not parse: {err}")))?;
    let node = doc.root_element();
    let outer = doc.root().children().filter(roxmltree::Node::is_comment);
    Ok(Parsed {
        outer_comments: outer.map(|c| c.text().unwrap_or_default().to_owned()).collect(),
        root: convert(node, 0)?,
    })
}

/// The prefix of the name at the start of `text`.
fn prefix(text: &str) -> String {
    let name = text.split(|c: char| c.is_whitespace() || matches!(c, '/' | '>' | '=')).next().unwrap_or_default();
    name.split_once(':').map_or_else(String::new, |(prefix, _)| prefix.to_owned())
}

/// The value of an attribute as HTML reads it, when that is not how XML does. The numbers HTML reads as another
/// character are a finding of their own ([`crate::raw`]).
fn html_value(raw: &str, value: &str) -> Option<String> {
    if !raw.contains(['\n', '\r', '\t']) {
        return None;
    }
    let raw = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut parts = raw.split('&');
    let mut html = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (name, rest) = part.split_once(';').unwrap_or((part, ""));
        let number = name.strip_prefix('#').and_then(|n| {
            n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |hex| u32::from_str_radix(hex, 16).ok())
        });
        html.push(match name {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => number.and_then(char::from_u32).unwrap_or(char::REPLACEMENT_CHARACTER),
        });
        html.push_str(rest);
    }
    (html != value).then_some(html)
}

fn convert(node: roxmltree::Node<'_, '_>, depth: usize) -> Result<Element, Refused> {
    if depth > DEPTH_LIMIT {
        return Err(Refused(format!("nesting deeper than {DEPTH_LIMIT} elements")));
    }
    let tag = node.tag_name();
    let input = node.document().input_text();
    let raw = |range: std::ops::Range<usize>| input.get(range).unwrap_or_default();
    let attrs = node
        .attributes()
        .map(|a| Attr {
            ns: a.namespace().unwrap_or_default().to_owned(),
            local: a.name().to_owned(),
            value: a.value().to_owned(),
            html: html_value(raw(a.range_value()), a.value()),
            prefix: prefix(raw(a.range_qname())),
        })
        .collect();
    let mut children: Vec<Node> = Vec::new();
    for child in node.children() {
        if child.is_element() {
            children.push(Node::Element(convert(child, depth + 1)?));
        } else if child.is_comment() {
            children.push(Node::Comment(child.text().unwrap_or_default().to_owned()));
        } else if child.is_text() {
            let text = child.text().unwrap_or_default();
            if let Some(Node::Text(last)) = children.last_mut() {
                last.push_str(text); // a dropped processing instruction joined the two texts
            } else {
                children.push(Node::Text(text.to_owned()));
            }
        }
    }
    Ok(Element {
        ns: tag.namespace().unwrap_or_default().to_owned(),
        local: tag.name().to_owned(),
        attrs,
        children,
        prefix: prefix(raw(node.range().start + 1..node.range().end)),
    })
}

/// Prefixes as `ElementTree` chose them: registered ones first, `ns0`, `ns1`, ... for the rest in document order.
struct Prefixes {
    map: HashMap<String, String>,
    declared: Vec<(String, String)>, // (prefix, uri), every namespace used except xml
}

impl Prefixes {
    fn collect(root: &Element) -> Self {
        let mut this = Self { map: HashMap::new(), declared: Vec::new() };
        this.walk(root);
        this.declared.sort();
        this
    }

    fn walk(&mut self, e: &Element) {
        self.add(&e.ns);
        for a in &e.attrs {
            self.add(&a.ns);
        }
        for child in &e.children {
            if let Node::Element(c) = child {
                self.walk(c);
            }
        }
    }

    fn add(&mut self, uri: &str) {
        if uri.is_empty() || self.map.contains_key(uri) {
            return;
        }
        let prefix = match uri {
            SVG => String::new(),
            XLINK => "xlink".to_owned(),
            XML => "xml".to_owned(),
            _ => format!("ns{}", self.declared.len()),
        };
        if prefix != "xml" {
            self.declared.push((prefix.clone(), uri.to_owned()));
        }
        self.map.insert(uri.to_owned(), prefix);
    }

    fn qname(&self, ns: &str, local: &str) -> String {
        match self.map.get(ns).map(String::as_str) {
            None | Some("") => local.to_owned(),
            Some(prefix) => format!("{prefix}:{local}"),
        }
    }
}

/// The element as `ElementTree.tostring(root, encoding="unicode")` wrote it.
pub fn serialize(root: &Element) -> String {
    let prefixes = Prefixes::collect(root);
    let mut out = String::new();
    write_element(root, &prefixes, true, &mut out);
    out
}

fn write_element(e: &Element, prefixes: &Prefixes, is_root: bool, out: &mut String) {
    let tag = prefixes.qname(&e.ns, &e.local);
    out.push('<');
    out.push_str(&tag);
    if is_root {
        for (prefix, uri) in &prefixes.declared {
            let name = if prefix.is_empty() { "xmlns".to_owned() } else { format!("xmlns:{prefix}") };
            push_attr(out, &name, uri);
        }
    }
    for a in &e.attrs {
        push_attr(out, &prefixes.qname(&a.ns, &a.local), &a.value);
    }
    if e.children.is_empty() {
        out.push_str(" />");
        return;
    }
    out.push('>');
    for child in &e.children {
        match child {
            Node::Element(c) => write_element(c, prefixes, false, out),
            Node::Text(t) => escape_text(t, out),
            Node::Comment(c) => {
                out.push_str("<!--");
                out.push_str(c);
                out.push_str("-->");
            }
        }
    }
    out.push_str("</");
    out.push_str(&tag);
    out.push('>');
}

fn push_attr(out: &mut String, name: &str, value: &str) {
    out.push(' ');
    out.push_str(name);
    out.push_str("=\"");
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\r' => out.push_str("&#13;"),
            '\n' => out.push_str("&#10;"),
            '\t' => out.push_str("&#09;"),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn escape_text(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            c => out.push(c),
        }
    }
}
