//! An SVG is read by an XML parser as a file and by the HTML parser when a page inlines it. The checks read XML, so a
//! file that passes must give the same elements, attributes and style sheets in both. html5ever, the parser of Servo,
//! is the HTML side here.

#![expect(clippy::expect_used, reason = "a test fails loudly")]

use html5ever::tendril::TendrilSink as _;
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use proptest::prelude::*;

const SVG: &str = "http://www.w3.org/2000/svg";

/// One element: namespace, name in HTML's terms, sorted attributes, and its own text. The text of a `<title>` or
/// `<desc>` is left out: it is shown nowhere, and HTML reads a CDATA section in it as a comment.
type Seen = (String, String, Vec<(String, String)>, String);

fn seen(ns: &str, local: &str, attrs: impl Iterator<Item = (String, String)>, text: String) -> Seen {
    let mut attrs: Vec<_> = attrs.collect();
    attrs.sort();
    (ns.to_owned(), local.to_owned(), attrs, if matches!(local, "title" | "desc") { String::new() } else { text })
}

fn walk_html(node: &Handle, out: &mut Vec<Seen>) {
    if let NodeData::Element { name, attrs, .. } = &node.data {
        let attrs = attrs.borrow();
        let attrs = attrs
            .iter()
            .filter(|a| !a.name.local.starts_with("xmlns") && &*a.name.ns != "http://www.w3.org/2000/xmlns/")
            .map(|a| (a.name.local.to_string(), a.value.to_string()));
        let children = node.children.borrow();
        if &*name.local == "body" {
            // What the page shows beside the drawing: nothing.
            let shown = children.iter().filter_map(|c| match &c.data {
                NodeData::Text { contents } => Some(contents.borrow().trim().to_owned()),
                _ => None,
            });
            out.push(seen("", "body", std::iter::empty(), shown.collect()));
        }
        let text = children.iter().filter_map(|c| match &c.data {
            NodeData::Text { contents } => Some(contents.borrow().to_string()),
            _ => None,
        });
        out.push(seen(&name.ns, &name.local, attrs, text.collect()));
    }
    for child in node.children.borrow().iter() {
        walk_html(child, out);
    }
}

/// HTML writes the name of a `data-` attribute in lower case.
fn lower_data(name: String) -> String {
    if name.starts_with("data-") { name.to_lowercase() } else { name }
}

/// What a page gets when it holds `text` in its body.
fn as_html(text: &str) -> Vec<Seen> {
    let page = format!("<!DOCTYPE html><html><head></head><body>{text}</body></html>");
    let dom = html5ever::parse_document(RcDom::default(), html5ever::ParseOpts::default()).one(page);
    let mut out = Vec::new();
    walk_html(&dom.document, &mut out);
    out.into_iter()
        .filter(|(ns, name, ..)| ns.is_empty() || !matches!(name.as_str(), "html" | "head" | "body"))
        .collect()
}

fn as_xml(text: &str) -> Vec<Seen> {
    let doc = roxmltree::Document::parse(text).expect("XML");
    let body = seen("", "body", std::iter::empty(), String::new());
    let elements = doc.descendants().filter(roxmltree::Node::is_element);
    std::iter::once(body)
        .chain(elements.map(|e| {
            let tag = e.tag_name();
            let attrs = e.attributes().map(|a| (a.name().to_owned(), a.value().to_owned()));
            let attrs = attrs.map(|(name, value)| (lower_data(name), value));
            let text = e.children().filter(roxmltree::Node::is_text).filter_map(|c| c.text()).collect();
            seen(tag.namespace().unwrap_or_default(), tag.name(), attrs, text)
        }))
        .collect()
}

/// `check` finds something, and what `fix` writes is clean and reads the same both ways.
fn refused_then_fixed(text: &str) -> String {
    assert_ne!(svgward::inspect(text), Ok(vec![]), "passes check: {text}");
    let (out, _) = svgward::sanitize(text).expect("fixable");
    assert_eq!(svgward::inspect(&out), Ok(vec![]), "{out}");
    assert_eq!(as_html(&out), as_xml(&out), "{out}");
    out
}

fn spaced(seen: Vec<Seen>) -> Vec<Seen> {
    let spaced = |(ns, name, attrs, text): Seen| {
        let attrs = attrs.into_iter().map(|(name, value)| (name, value.replace(['\n', '\t'], " ")));
        (ns, name, attrs.collect(), text)
    };
    seen.into_iter().map(spaced).collect()
}

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"{SVG}\">{body}</svg>")
}

#[test]
fn a_comment_that_html_ends_early_is_a_finding() {
    for comment in ["<!--><b class='x'/>-->", "<!---><b class='x'/>-->"] {
        for text in [svg(comment), format!("{comment}{}", svg("")), format!("{}{comment}", svg("<g/>"))] {
            assert_ne!(as_html(&text), as_xml(&text), "the parsers agree: {text}");
            assert!(!refused_then_fixed(&text).contains("<b"), "{text}");
        }
    }
}

#[test]
fn a_comment_the_fixed_file_could_not_keep_is_a_finding() {
    for comment in ["<!-- <!doctype x> -->", "<!-- <?x ?> -->", "<!-- <? -->"] {
        assert_eq!(refused_then_fixed(&svg(&format!("a{comment}b"))), svg("ab"));
    }
}

#[test]
fn a_style_end_tag_inside_a_sheet_is_a_finding() {
    for sheet in ["<![CDATA[/* </style><b/> */]]>", "/* &lt;/style> */", "<!-- </style><b/> -->"] {
        refused_then_fixed(&svg(&format!("<style>{sheet}</style>")));
    }
}

#[test]
fn markup_inside_a_title_or_desc_is_a_finding() {
    // HTML reads the children of these two as HTML elements: raw text in <style>, no CDATA, no self-closing tags.
    for (body, fixed) in [
        ("<desc><a><![CDATA[x><b class='x'/>]]></a></desc>", "<desc />"),
        ("<title>t<style><!-- @import 'x'; --></style></title>", "<title>t</title>"),
        ("<desc><style/></desc><text>*{fill:url(//e.example)}</text><style>a{}</style>", ""),
    ] {
        let text = svg(body);
        assert_ne!(as_html(&text), as_xml(&text), "the parsers agree: {text}");
        let out = refused_then_fixed(&text);
        assert!(fixed.is_empty() || out == svg(fixed), "{out}");
    }
}

#[test]
fn a_prefixed_root_is_a_finding_that_fix_rewrites() {
    let text = format!("<s:svg xmlns:s=\"{SVG}\"><s:text><![CDATA[x><b class='x'/>]]></s:text></s:svg>");
    assert_ne!(as_html(&text), as_xml(&text));
    refused_then_fixed(&text);
    assert_ne!(svgward::inspect(&format!("\u{feff}{text}")), Ok(vec![]));
}

#[test]
fn an_instruction_named_like_the_declaration_is_a_finding() {
    for pi in ["<?XML x><b class='x'/>?>", "<?xMl\nx?>"] {
        if let Ok(found) = svgward::inspect(&svg(pi)) {
            assert!(!found.is_empty(), "{pi}");
        }
    }
}

#[test]
fn ordinary_comments_sheets_and_titles_stay_clean() {
    for body in [
        "<!-- Generator: an editor --><g/>",
        "<!-- <rect width=\"1\"/> --><g/>",
        "<style><!-- a > b --> a > b { fill: red }</style>",
        "<style><![CDATA[ a > b { fill: red } @media (100px < width) { a { fill: blue } } ]]></style>",
        "<title>a &lt;b> <![CDATA[<c>]]></title><desc>d<!-- e --></desc>",
        "<text><![CDATA[x><y>]]></text>",
    ] {
        let text = format!("<?xml version=\"1.0\"?>\n<!-- a licence -->\n{}\n", svg(body));
        assert_eq!(svgward::inspect(&text), Ok(vec![]), "{text}");
        assert_eq!(as_html(&text), as_xml(&text), "{text}");
        let (out, removed) = svgward::sanitize(&text).expect("clean");
        assert_eq!(removed, Vec::<String>::new());
        assert_eq!(as_html(&out), as_xml(&text), "{text}");
    }
}

/// Attributes without a raw line break in the value must be the same in both; `fix` writes no raw one.
fn attribute() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["class", "id", "style", "fill", "data-X", "aria-label", "attributeName"])
}

/// Text that a parser may read as more than text.
fn payload() -> impl Strategy<Value = String> {
    let part = prop::sample::select(vec![
        ">",
        "->",
        "-",
        "<",
        "/",
        "!",
        "?",
        "x",
        " ",
        "</style>",
        "</title>",
        "</desc>",
        "</svg>",
        "<b class='x'/>",
        "<style>",
        "<!--",
        "<!doctype",
        "<?x ?>",
        "<![CDATA[",
        "]]",
        "/*",
        "*/",
        "\"",
        "'",
        "&",
        "a{fill:red}",
        "\n",
        "\t",
        "\\",
        "url(#a",
        "image-set(",
        "\"//e.example\"",
        ")",
        ";",
    ]);
    prop::collection::vec(part, 0..6).prop_map(|parts| parts.concat())
}

fn node() -> impl Strategy<Value = String> {
    let escaped = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace("]]>", "]]&gt;");
    let leaf = prop_oneof![
        payload().prop_map(|p| format!("<!--{p}-->")),
        payload().prop_map(|p| format!("<![CDATA[{p}]]>")),
        payload().prop_map(|p| format!("<?p {p}?>")),
        payload().prop_map(move |p| escaped(&p)),
        (attribute(), payload())
            .prop_map(move |(name, p)| format!("<g {name}=\"{}\"/>", escaped(&p).replace('"', "&quot;"))),
        prop::sample::select(vec!["&#x80;", "&#133;", "&#xA0;", "&#10;", "&#13;"]).prop_map(str::to_owned),
        Just(format!("<s:g xmlns:s=\"{SVG}\"><![CDATA[x]]></s:g>")),
        Just("<use xmlns:x=\"http://www.w3.org/1999/xlink\" x:href=\"#a\"/>".to_owned()),
        Just("<g data-A=\"1\" data-a=\"2\"/>".to_owned()),
        prop::sample::select(vec!["<style/>", "<title/>", "<desc/>", "<b/>", "<image/>"]).prop_map(str::to_owned),
    ];
    leaf.prop_recursive(4, 24, 4, |inner| {
        let tag = prop::sample::select(vec!["g", "style", "title", "desc", "a", "text", "svg", "foreignObject"]);
        (tag, prop::collection::vec(inner, 0..4)).prop_map(|(t, body)| format!("<{t}>{}</{t}>", body.concat()))
    })
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn what_passes_reads_the_same_in_html(
        before in prop::option::of(payload()),
        body in prop::collection::vec(node(), 0..5),
        prefixed in prop::bool::weighted(0.1),
    ) {
        let before = before.map_or_else(String::new, |p| format!("<!--{p}-->"));
        let (open, close) =
            if prefixed { (format!("<s:svg xmlns:s=\"{SVG}\" xmlns=\"{SVG}\">"), "</s:svg>") } else { (format!("<svg xmlns=\"{SVG}\">"), "</svg>") };
        let text = format!("{before}{open}{}{close}", body.concat());
        let Ok(findings) = svgward::inspect(&text) else { return Ok(()) };
        if findings.is_empty() {
            // A line break that stays is one where a space means the same.
            prop_assert_eq!(spaced(as_html(&text)), spaced(as_xml(&text)), "check passed:\n{}", text);
        }
        let (out, removed) = svgward::sanitize(&text).expect("inspect accepted it");
        prop_assert_eq!(removed, findings);
        prop_assert_eq!(svgward::inspect(&out), Ok(vec![]), "fixed output has findings:\n{}\n->\n{}", text, out);
        prop_assert_eq!(as_html(&out), as_xml(&out), "fixed output reads two ways:\n{}\n->\n{}", text, out);
    }
}
