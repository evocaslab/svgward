//! CSS and stylesheet checks over many spellings: each attack is found by `check` and gone after `fix`, which writes a
//! fixed point; each benign input stays clean.

#![expect(clippy::expect_used, reason = "a test fails loudly on input that does not parse")]

const OPEN: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\">";
const URL: &str = "https://evil.example/a.png";

/// A value written inside a double-quoted XML attribute; `&#..;` references in the input are kept.
fn attr_value(css: &str) -> String {
    css.replace('"', "&quot;").replace('<', "&lt;")
}

fn style_attr(css: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" style=\"{}\"/>", attr_value(css))
}

fn style_element(body: &str) -> String {
    format!("{OPEN}<style>{body}</style></svg>")
}

fn rect(name: &str, value: &str) -> String {
    format!("{OPEN}<rect width=\"1\" {name}=\"{}\"/></svg>", attr_value(value))
}

/// Text that reaches a stylesheet in more than one XML node.
fn split_text() -> Vec<String> {
    [
        format!("<!-- -->@import \"{URL}\";"),
        format!("<!----><!---->a{{b:url({URL})}}"),
        format!("rect{{}}<!-- -->@import \"{URL}\";"),
        format!("@imp<!-- -->ort \"{URL}\";"),
        format!("a{{b:u<!-- -->rl({URL})}}"),
        format!("<![CDATA[]]><!-- -->@import \"{URL}\";"),
        format!("<!-- --><![CDATA[@import \"{URL}\";]]>"),
        format!("<?p?>@import \"{URL}\";"),
        format!("a{{}}<?p x?>@import \"{URL}\";"),
        format!("<g/>@import \"{URL}\";"),
        format!("a{{}}<g>x</g>@import \"{URL}\";"),
        format!("@im<g/>port \"{URL}\";"),
        format!("a{{b:url(\"#<script/>\")}}@import \"{URL}\";"),
        format!("/*<g/>*/@import \"{URL}\";"),
    ]
    .iter()
    .map(|body| style_element(body))
    .collect()
}

/// CSS declarations that fetch, in a `style` attribute and in a `<style>` element.
fn declarations() -> Vec<String> {
    let mut all = vec![
        // comment marks inside strings
        format!("b:url(\"#/*\"),url(\"{URL}\"),url(\"*/#a\")"),
        format!("b:url('#/*'),url('{URL}'),url('*/#a')"),
        format!("content:\"/*\";b:image-set(\"{URL}\" 1x);content:\"*/\""),
        format!("c:\"\\\"/*\";b:url({URL});d:\"*/\""),
        format!("b:url(#/*);c:url({URL});d:url(#*/)"),
        format!("b:url(#a\\)/*);c:url({URL});d:e*/"),
        // a line break ends the first string, so the second quote opens one
        format!("c:\"&#10;\"/*\";b:url({URL});d:\"*/\""),
        format!("b:url(\"#/*\") src(\"{URL}\") url(\"*/\")"),
        // functions that take a bare string
        format!("b:image-set(\"{URL}\" 1x)"),
        format!("b:image-set('{URL}' 1x)"),
        format!("b:IMAGE-SET(\"{URL}\" 1x)"),
        format!("b:-webkit-image-set(\"{URL}\" 1x)"),
        format!("b:-moz-image-set(\"{URL}\" 1x)"),
        format!("b:image(\"{URL}\")"),
        format!("b:image(ltr \"{URL}\", red)"),
        format!("b:cross-fade(\"{URL}\" 50%, url(#a))"),
        format!("b:-webkit-cross-fade(url(#a), \"{URL}\", 50%)"),
        format!("b:-moz-image-rect(\"{URL}\",0,0,1,1)"),
        format!("b:src(\"{URL}\")"),
        format!("b:image-set(url(#a) 1x, \"{URL}\" 2x)"),
        format!("b:image-set(type(\"image/png\") \"{URL}\" 1x)"),
        format!("b:image-set(linear-gradient(red,blue) 1x, \"{URL}\" 2x)"),
        format!("b:image\\2d set(\"{URL}\" 1x)"),
        format!("b:\\69mage-set(\"{URL}\" 1x)"),
        format!("b:image-set(/**/\"{URL}\"/**/1x)"),
        format!("b:image-set(\"{URL}\""),
        // a string that arrives by substitution
        format!("--u:\"{URL}\";b:image-set(var(--u) 1x)"),
        format!("--u:\"{URL}\";b:src(var(--u))"),
        "b:image-set(var(--u) 1x)".to_owned(),
        "b:image(env(x))".to_owned(),
        "b:image-set(attr(data-u) 1x)".to_owned(),
        "b:src(var(--u))".to_owned(),
        "b:image-set(--f() 1x)".to_owned(),
        // bad url tokens
        format!("b:url({URL} x)"),
        format!("b:url(#a\"{URL})"),
    ];
    // a hex escape ends with one white space: CR LF counts as one
    // (form feed is not an XML character; css.rs tests it)
    for space in ["&#13;", "&#10;", "&#13;&#10;", "&#9;", " ", "\r\n", "\r", "\n", "\t", ""] {
        all.push(format!("b:\\75{space}rl(\"{URL}\")"));
        all.push(format!("b:\\000075{space}rl({URL})"));
        all.push(format!("b:image-se\\74{space}(\"{URL}\" 1x)"));
    }
    // inside a string, an escaped line break continues the string
    for newline in ["&#13;", "&#10;", "&#13;&#10;"] {
        all.push(format!("b:url(\"#/\\{newline}*\"),url(\"{URL}\"),url(\"*/#a\")"));
    }
    all
}

/// Values of presentation and animation attributes, which a browser reads as CSS.
fn attributes() -> Vec<String> {
    let mut all = Vec::new();
    for name in ["fill", "mask", "filter", "clip-path", "stroke", "marker-end"] {
        all.push(rect(name, &format!("\\75rl({URL}#a)")));
        all.push(rect(name, &format!("image-set(\"{URL}\" 1x)")));
    }
    all.push(format!("{OPEN}<set attributeName=\"fill\" to=\"\\75rl({URL}#a)\"/></svg>"));
    // a browser splits `values` at `;` and reads each part alone
    for first in ["url(#a)", "'", "&quot;", "/*", "url(#a", "("] {
        all.push(format!("{OPEN}<animate attributeName=\"mask\" values=\"{first};u\\72l({URL})\"/></svg>"));
    }
    all.push(format!("{OPEN}<animate attributeName=\"mask\" values=\"image-set(;'{URL}' 1x\"/></svg>"));
    all
}

fn processing_instructions() -> Vec<String> {
    vec![
        format!("<?xml-stylesheet href=\"{URL}?a>b\"?>{OPEN}</svg>"),
        format!("<?xml-stylesheet title=\">\" href=\"{URL}\"?>{OPEN}</svg>"),
        format!("<?xml-stylesheet\nhref=\"{URL}\"\ntitle=\"a>b\"?>{OPEN}</svg>"),
    ]
}

fn open_cases(cases: &[String]) -> Vec<String> {
    let mut open = Vec::new();
    for case in cases {
        if svgward::inspect(case).expect(case).is_empty() {
            open.push(format!("not found: {case:?}"));
            continue;
        }
        let (out, _) = svgward::sanitize(case).expect("fixed");
        let (again, removed) = svgward::sanitize(&out).expect("fixed output parses");
        let stable = removed.is_empty() && again == out;
        if !stable || out.contains("evil.example") {
            open.push(format!("not fixed: {case:?} -> {out:?}"));
        }
    }
    open
}

#[test]
fn attacks_are_found_and_fixed() {
    let mut cases = split_text();
    for css in declarations() {
        cases.push(style_attr(&css));
        cases.push(style_element(&format!("a{{{}}}", css.replace('<', "&lt;"))));
    }
    cases.extend(attributes());
    cases.extend(processing_instructions());
    let open = open_cases(&cases);
    assert!(open.is_empty(), "{} of {} open:\n{}", open.len(), cases.len(), open.join("\n"));
}

#[test]
fn benign_css_stays_clean() {
    let mut cases = vec![
        style_element("<!-- note -->rect { fill: url(#g) }<!-- end -->"),
        style_element("<![CDATA[ a > b { fill: url(\"#g\") } ]]>"),
        rect("aria-label", "image of a \"cat\""),
        rect("fill", "url(#g) red"),
    ];
    for css in [
        "b:url(\"#/*\"),url(\"#*/a\")",
        "b:image-set(url(#a) 1x)",
        "b:image-set(\"#a\" type(\"image/png\") 1x, \"#b\" 2x)",
        "b:cross-fade(url(#a) 50%, linear-gradient(rgb(0 0 0), blue))",
        "font-family:\"Some Font\", 'x/*y'",
        "content:\"image-set('https://example.org/a')\"",
        "c:red /* image-set(\"https://example.org/a\") */",
        "width:calc(1px + var(--w))",
        "fill:\\75\r\nrl(#g)",
    ] {
        cases.push(style_attr(css));
        cases.push(style_element(&format!("a{{{css}}}")));
    }
    for case in cases {
        assert_eq!(svgward::inspect(&case), Ok(vec![]), "{case}");
    }
}
