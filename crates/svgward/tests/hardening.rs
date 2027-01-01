//! What a file may hide from a check that reads it once: a second reading by HTML, a limit reached only after `fix`,
//! a drawing that grows by markers, animations, custom properties or a sheet, and input that is slow to read.

#![expect(clippy::expect_used, reason = "a test fails loudly")]

use std::time::{Duration, Instant};

const SVG: &str = "http://www.w3.org/2000/svg";
const XLINK: &str = "http://www.w3.org/1999/xlink";

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"{SVG}\">{body}</svg>")
}

fn refused(text: &str) -> bool {
    svgward::inspect(text).is_err()
}

fn clean(text: &str) {
    assert_eq!(svgward::inspect(text), Ok(vec![]), "{text}");
}

/// `check` finds something, and what `fix` writes is clean.
fn found_then_fixed(text: &str) -> String {
    let findings = svgward::inspect(text).expect("not refused");
    assert_ne!(findings, Vec::<String>::new(), "passes check: {text}");
    let (out, _) = svgward::sanitize(text).expect("fixable");
    clean(&out);
    out
}

fn each(range: impl Iterator<Item = usize>, item: impl Fn(usize) -> String) -> String {
    range.map(item).collect::<Vec<_>>().concat()
}

/// Seven patterns of ten paths, each painted with the one below; `paint` writes how a level names it.
fn patterns(paint: impl Fn(usize) -> (String, String)) -> String {
    let level = |n: usize| {
        let (before, path) = if n == 0 { (String::new(), "<path/>".to_owned()) } else { paint(n - 1) };
        format!("<pattern id=\"a{n}\"><g>{before}{}</g></pattern>", path.repeat(10))
    };
    let (before, path) = paint(6);
    format!("{}<g>{before}{path}</g>", each(0..7, level))
}

// The raw text of an attribute.

#[test]
fn a_raw_line_break_does_not_hide_a_load_from_the_check() {
    for space in ["\n", "\r\n", "\r"] {
        let style = format!("a:'{space};mask-image:image-set(&quot;//evil.example/x&quot; 1x);b:'");
        let out = found_then_fixed(&svg(&format!("<rect style=\"{style}\"/>")));
        assert!(!out.contains("evil"), "{out}");
        let fill = format!("'{space} image-set(&quot;//evil.example/x&quot; 1x) '");
        assert!(!found_then_fixed(&svg(&format!("<rect fill=\"{fill}\"/>"))).contains("evil"));
    }
}

#[test]
fn a_raw_line_break_that_changes_a_value_is_a_finding() {
    for attr in ["style=\"font-family:'A\nB'\"", "style=\"a:\\\n;b:c\"", "id=\"a\nb\"", "id=\"a\tb\"", "href=\"#a\nb\""]
    {
        let out = found_then_fixed(&svg(&format!("<use {attr}/>")));
        assert!(!out.contains(['\n', '\t']), "{out}");
    }
    // A bomb that only HTML sees: its ids hold a line break, its links name one.
    let bomb = each(0..6, |n| format!("<g id=\"a\n{}\">{}</g>", n + 1, format!("<use href=\"#a%0A{n}\"/>").repeat(10)));
    assert_ne!(svgward::inspect(&svg(&bomb)), Ok(vec![]));
}

#[test]
fn ordinary_line_breaks_in_attributes_stay_clean() {
    for attr in [
        "style=\"\n  fill: red;\n\tfont-family: 'Open Sans',\n    \\41rial;\n\"",
        "d=\"M0 0\n\tL1 1\r\n\"",
        "class=\"a\nb\"",
        "aria-label=\"it's\none\"",
        "fill=\"url(#a\n)\"",
        "style=\"a:'&#10;'\"",
        "href=\"\n#a\n\"",
    ] {
        clean(&svg(&format!("<use {attr}/>")));
    }
    clean(&svg("<image href=\"data:image/png;base64,AA\n  AA\"/>"));
}

#[test]
fn a_character_reference_that_html_remaps_is_a_finding() {
    for reference in ["&#x80;", "&#x0080;", "&#128;", "&#x9F;", "&#159;"] {
        for body in [format!("<text>{reference}</text>"), format!("<g id=\"{reference}\"/>")] {
            let out = found_then_fixed(&svg(&body));
            assert!(!out.contains("&#"), "{out}");
        }
    }
    clean(&svg("<text>&#xA0;&#x20AC;&#127;<!-- &#x80; --><![CDATA[&#x80;]]></text>"));
}

// Names.

#[test]
fn a_prefix_below_an_unprefixed_root_is_a_finding() {
    let text = svg(&format!("<s:text xmlns:s=\"{SVG}\"><s:tspan>a</s:tspan></s:text>"));
    assert_eq!(found_then_fixed(&text), svg("<text><tspan>a</tspan></text>"));
}

#[test]
fn xlink_under_another_prefix_is_a_finding() {
    for prefix in ["x", "XLINK"] {
        let text = svg(&format!("<use xmlns:{prefix}=\"{XLINK}\" {prefix}:href=\"#a\"/>"));
        assert!(found_then_fixed(&text).contains(" xlink:href=\"#a\""));
    }
    clean(&svg(&format!("<use xmlns:xlink=\"{XLINK}\" xlink:href=\"#a\" href=\"#a\"/>")));
}

#[test]
fn attribute_names_that_differ_only_in_case_are_a_finding() {
    let out = found_then_fixed(&svg("<g data-A=\"1\" data-a=\"2\"/>"));
    assert_eq!(out, svg("<g data-A=\"1\" />"));
}

#[test]
fn a_malformed_xml_declaration_is_a_finding() {
    for declaration in [
        "<?xml version=\"1.0> leaked text \"?>",
        "<?xml version=\"1.0\" standalone=\"> leaked\"?>",
        "<?xml version=\"1.0\" > leaked ?>",
    ] {
        let text = format!("{declaration}{}", svg(""));
        if svgward::inspect(&text).is_ok() {
            assert!(!found_then_fixed(&text).contains("leaked"));
        }
    }
    for declaration in [
        "<?xml version=\"1.0\"?>",
        "\u{feff}<?xml version='1.0' encoding='UTF-8'?>\n",
        "<?xml version=\"1.0\" encoding=\"utf-8\" standalone=\"no\" ?>",
    ] {
        clean(&format!("{declaration}{}", svg("")));
    }
}

// The output of `fix`.

#[test]
fn fix_does_not_call_a_file_fixed_that_check_refuses() {
    let bomb = |link: &str, decoy: &str| {
        let levels = each(1..7, |n| {
            format!("<g id=\"a{n}\">{}</g>", format!("<use {}/>", link.replace('N', &(n - 1).to_string())).repeat(10))
        });
        format!(
            "<svg xmlns=\"{SVG}\" xmlns:xlink=\"{XLINK}\">{decoy}<g id=\"a0\"><path/></g>{levels}<use {}/></svg>",
            link.replace('N', "6")
        )
    };
    let hidden_link = bomb("href=\"http://x/\" xlink:href=\"#aN\"", "");
    let decoy = bomb("href=\"#aN\"", &each(0..7, |n| format!("<foo id=\"a{n}\"/>")));
    for text in [hidden_link, decoy] {
        assert_ne!(svgward::inspect(&text), Ok(vec![]));
        assert!(svgward::sanitize(&text).is_err(), "called fixed: {text}");
    }
}

// What a drawing costs.

#[test]
fn a_marker_is_counted_for_every_vertex() {
    let level = |vertices: &str| {
        each(0..4, |n| {
            let link = if n == 0 { String::new() } else { format!("marker-mid=\"url(#a{})\"", n - 1) };
            format!("<marker id=\"a{n}\"><path {link} {vertices}/></marker>")
        }) + &format!("<path marker-mid=\"url(#a3)\" {vertices}/>")
    };
    for (count, bomb) in [(100, true), (3, false)] {
        for shape in [format!("d=\"M0 0{}\"", "h1".repeat(count)), format!("d=\"M0 0h{}\"", "-1".repeat(count))] {
            assert_eq!(refused(&svg(&level(&shape))), bomb, "{shape}");
        }
    }
    let path = format!("M0 0{}", "h1".repeat(3_000));
    let one =
        |attrs: &str| svg(&format!("<marker id=\"m\">{}</marker><path {attrs} d=\"{path}\"/>", "<path/>".repeat(500)));
    clean(&one("marker-end=\"url(#m)\""));
    assert!(refused(&one("style=\"marker:url(#m)\"")));
    assert!(refused(&one("style=\"mark\\65r-mid:url(#m)\"")));
    let animated = svg(&format!(
        "<marker id=\"m\">{}</marker><path marker-mid=\"url(#m)\"><set attributeName=\"d\" to=\"{path}\"/></path>",
        "<path/>".repeat(500)
    ));
    assert!(refused(&animated));
}

#[test]
fn patterns_named_by_animations_custom_properties_and_sheets_are_counted() {
    let plain = |_: usize| (String::new(), "<path/>".to_owned());
    clean(&svg(&patterns(plain)));
    for name in ["fill", "stroke"] {
        for value in ["to=\"url(#aN)\"", "values=\"red;'; url(#aN)\""] {
            let set = |n: usize| {
                let value = value.replace('N', &n.to_string());
                (format!("<animate attributeName=\"{name}\" {value}/>"), "<path/>".to_owned())
            };
            assert!(refused(&svg(&patterns(set))), "{name} {value}");
        }
    }
    let by_link = patterns(|n| (String::new(), format!("<path id=\"p{n}\"/>")))
        + &each(0..7, |n| format!("<set href=\"#a{}\" attributeName=\"fill\" to=\"url(#a{n})\"/>", n + 1))
        + "<path id=\"a7\" fill=\"url(#a6)\"/>";
    assert!(refused(&svg(&by_link)));
    let custom = |n: usize| (String::new(), format!("<g style=\"--v:url(#a{n})\"><path style=\"fill:var(--v)\"/></g>"));
    assert!(refused(&svg(&patterns(custom))));
    let sheets = [".cN{fill:url(#aN)}", "@media all{path.cN:hover{stroke:url( '#aN' )}}", "g{.cN{fill:u\\72l(#aN)}}"];
    for sheet in sheets {
        let sheet = each(0..7, |n| sheet.replace('N', &n.to_string()));
        let class = |n: usize| (String::new(), format!("<path class=\"x c{n}\"/>"));
        assert!(refused(&svg(&format!("<style>{sheet}</style>{}", patterns(class)))), "{sheet}");
    }
}

#[test]
fn a_custom_property_that_multiplies_itself_is_counted() {
    let doubling = each(1..30, |n| format!("--v{n}:var(--v{0}),var(--v{0});", n - 1));
    let text = svg(&format!("<mask id=\"m\"><path/></mask><path style=\"--v0:url(#m);{doubling}mask:var(--v29)\"/>"));
    assert!(refused(&text));
}

/// Seven levels of `tag`, each drawn by the next as `draw` writes it.
fn levels(tag: &str, draw: impl Fn(usize) -> String) -> String {
    let level = |n: usize| if n == 0 { "<path/>".repeat(10) } else { draw(n - 1) };
    each(0..7, |n| format!("<{tag} id=\"a{n}\">{}</{tag}>", level(n))) + &draw(6)
}

#[test]
fn a_class_is_compared_as_a_browser_compares_it() {
    // Only ASCII white space ends a name, only ASCII letters have two cases, and each name stands alone.
    for (selector, class) in [
        (".c\u{1680}xN", "c\u{1680}xN"),
        (".c\u{a0}xN", "b c\u{a0}xN"),
        (".cN\u{a0}", "cN\u{a0}"),
        (".cN\u{3000}", "cN\u{3000}\tb"),
        (".xN\u{3a3}.xN\u{3a3}", "xN\u{3a3}"),
        (".xN\u{3a3}", "xN\u{3a3} b"),
        (".\u{130}N", "\u{130}N"),
        (".CN", "cN"),
        (".c\\4e N", "cNN"),
        ("path[class],svg[class]", "cN"),
        (":is(.cN)", "cN"),
    ] {
        let name = |text: &str, n: usize| text.replace('N', &n.to_string());
        let sheet = each(0..7, |n| format!("{}{{fill:url(#a{n})}}", name(selector, n)));
        let drawn = levels("pattern", |n| format!("<path class=\"{}\"/>", name(class, n)).repeat(10));
        assert!(refused(&svg(&format!("<style>{sheet}</style>{drawn}"))), "{selector:?} {class:?}");
        let size = format!("<style>{}{{width:99999px}}</style>", name(selector, 1));
        let class = name(class, 1);
        assert!(refused(&format!("<svg xmlns=\"{SVG}\" class=\"{class}\">{size}</svg>")), "{selector:?} {class:?}");
    }
    clean(&svg("<style>.a{width:99999px} .c\u{a0}x{height:99999px}</style><g class=\"a c x\"/>"));
}

#[test]
fn a_value_taken_from_the_parent_is_counted() {
    for (tag, property) in [("mask", "mask"), ("clipPath", "clip-path"), ("mask", "-webkit-mask-image")] {
        let sheet = format!("<style>.i{{{property}:inherit}} .v{{{property}:var(--none, INHERIT)}}</style>");
        for path in [
            format!("<path style=\"{property}:inherit\"/>"),
            format!("<path style=\"{property}:var(--none,Inherit)\"/>"),
            format!("<path style=\"{property}:inh\\65rit\"/>"),
            "<path style=\"all:inherit\"/>".to_owned(),
            "<path class=\"i\"/>".to_owned(),
            "<path class=\"v\"/>".to_owned(),
            format!("<path><set attributeName=\"{property}\" to=\"inherit\"/></path>"),
        ] {
            let group = |n: usize| format!("<g style=\"{property}:url(#a{n})\">{}</g>", path.repeat(10));
            assert!(refused(&svg(&format!("{sheet}{}", levels(tag, group)))), "{path}");
            // The parent of a copy is the `<use>`.
            let copy = |n: usize| format!("<use href=\"#c\" style=\"{property}:url(#a{n})\"/>");
            let copied = format!("<defs><g id=\"c\" style=\"{property}:inherit\">{}</g></defs>", path.repeat(10));
            assert!(refused(&svg(&format!("{sheet}{copied}{}", levels(tag, copy)))), "copied {path}");
        }
    }
    let direct = |n: usize| format!("<g mask=\"url(#a{n})\">{}</g>", "<path mask=\"inherit\"/>".repeat(10));
    assert!(refused(&svg(&levels("mask", direct))));
    let plain = |n: usize| format!("<g mask=\"url(#a{n})\">{}</g>", "<path mask=\"none\"/>".repeat(10));
    clean(&svg(&levels("mask", plain)));
    clean(&svg("<mask id=\"m\"><rect/></mask><g mask=\"url(#m)\"><path mask=\"inherit\" fill=\"inherit\"/></g>"));
}

#[test]
fn a_pattern_inherits_from_the_elements_around_it() {
    for name in ["fill", "stroke", "--v"] {
        let used = if name == "--v" { "<path style=\"fill:var(--v)\"/>" } else { "<path/>" };
        let level = |n: usize| {
            let pattern = format!("<pattern id=\"a{n}\">{}</pattern>", used.repeat(10));
            if n == 0 { pattern } else { format!("<g style=\"{name}:url(#a{})\"><g>{pattern}</g></g>", n - 1) }
        };
        assert!(refused(&svg(&(each(0..7, level) + "<path fill=\"url(#a6)\"/>"))), "{name}");
    }
    clean(&svg("<g fill=\"url(#p)\"><pattern id=\"p\"><path/></pattern><mask id=\"m\"><rect/></mask><path/></g>"));
}

#[test]
fn path_data_taken_from_the_parent_is_counted() {
    let data = format!("M0 0{}", "h1".repeat(3_000));
    let marker = format!("<marker id=\"m\">{}</marker>", "<path/>".repeat(500));
    let inherits = format!("<g style=\"d:path('{data}')\"><path marker-mid=\"url(#m)\" style=\"d:inherit\"/></g>");
    assert!(refused(&svg(&format!("{marker}{inherits}"))));
    let clipped = "<g style=\"clip-path:url(#clip)\"><path marker-mid=\"url(#m)\" d=\"M0 0h1\"/></g>".repeat(100);
    clean(&svg(&format!("{marker}{clipped}")));
}

#[test]
fn an_animated_class_may_match_every_rule() {
    let sheet = each(0..7, |n| format!(".c{n}{{fill:url(#a{n})}}"));
    let draw =
        |attribute: &str, n: usize| format!("<path><set attributeName=\"{attribute}\" to=\"c{n}\"/></path>").repeat(10);
    let file = |attribute: &str| svg(&format!("<style>{sheet}</style>{}", levels("pattern", |n| draw(attribute, n))));
    assert!(refused(&file("class")));
    clean(&file("visibility"));
    let root = |attribute: &str| {
        svg(&format!("<style>.w{{width:99999px}}</style><set attributeName=\"{attribute}\" to=\"w\"/>"))
    };
    assert!(refused(&root("class")));
    clean(&root("visibility"));
}

#[test]
fn a_marker_that_takes_over_the_paint_of_its_shape_is_counted() {
    let file = |fill: &str| {
        svg(&format!(
            "<pattern id=\"p\">{}</pattern><marker id=\"m\">{}</marker>\
             <g marker-mid=\"url(#m)\"><path fill=\"url(#p)\" d=\"M0 0{}\"/></g>",
            "<path/>".repeat(500),
            format!("<path fill=\"{fill}\"/>").repeat(10),
            "h1".repeat(1_000)
        ))
    };
    assert!(refused(&file("context-fill")));
    assert!(refused(&file("CONTEXT-FILL")));
    clean(&file("red"));
}

#[test]
fn values_that_name_each_other_are_checked_quickly() {
    let quick = |name: &str, text: &str| {
        let start = Instant::now();
        let _ = svgward::sanitize(text);
        assert!(start.elapsed() < Duration::from_secs(8), "{name}: {:?}", start.elapsed());
    };
    let rule_sets = ["pattern{fill:url(#aN)}", "path{fill:url(#aN)}", "*{mask:url(#aN);fill:url(#aN);stroke:url(#aN)}"];
    for rule in rule_sets {
        for count in [12, 40, 300, 1_500] {
            let sheet = each(0..count, |n| rule.replace('N', &n.to_string()));
            let patterns = each(0..count, |n| format!("<pattern id=\"a{n}\"><path/></pattern>"));
            let text = svg(&format!("<style>{sheet}</style>{patterns}<path fill=\"url(#a0)\"/>"));
            quick(&format!("{count} of {rule}"), &text);
        }
    }
    let sizes = "width:calc(var(--a) + var(--a));".repeat(2_000);
    let doubling = each(0..30, |_| "--a:calc(var(--a) + var(--a));".to_owned());
    quick("sizes", &svg(&format!("<style>:root{{--a:1px;{doubling}{sizes}}}</style>")));
    let long = format!("--a:{};", "x".repeat(30_000));
    quick("a long word", &svg(&format!("<style>:root{{{long}{sizes}}}</style>")));
}

#[test]
fn ordinary_references_in_sheets_stay_clean() {
    let classes = concat!(
        "<style>:root{--ink:#000;--grad:url(#g)} .a{fill:url(#p)} .b,.c:hover{stroke:url(#g);marker-end:url(#m)}",
        "@media print{.a{fill:var(--ink)}} rect{mask:url(#k)}</style>",
        "<defs><linearGradient id=\"g\"><stop offset=\"0\"/></linearGradient><mask id=\"k\"><rect/></mask>",
        "<pattern id=\"p\"><path/><rect/><path/></pattern><marker id=\"m\"><path/></marker></defs>",
    );
    let shapes = "<path class=\"a b\" d=\"M0 0h1v1h-1z\"/><rect class=\"b\"/>".repeat(2_000);
    clean(&svg(&format!("{classes}{shapes}")));
    // A sheet that names a pattern for every shape names it inside the pattern too; a browser does not draw that.
    clean(&svg("<style>path{fill:url(#p)}</style><pattern id=\"p\"><path/></pattern><path/>"));
}

#[test]
fn a_large_plain_file_is_refused_in_its_own_words() {
    let many = svgward::inspect(&svg(&"<path/>".repeat(10_001))).expect_err("over the limit");
    assert!(!many.0.contains("use"), "{many}");
}

#[test]
fn the_canvas_size_is_read_from_functions_sheets_and_animations() {
    let root = |style: &str| format!("<svg xmlns=\"{SVG}\" style=\"{style}\"/>");
    for size in ["calc(1e9px)", "calc(1px*99999*2)", "calc(1px/1e-9)", "max(1px,20000px)", "var(--x,1e9px)", "pow(9,9)"]
    {
        assert!(refused(&root(&format!("width:{size}"))), "{size}");
        assert!(refused(&format!("<svg xmlns=\"{SVG}\" width=\"{size}\"/>")), "{size}");
        assert!(refused(&svg(&format!("<style>svg{{height:{size}}}</style>"))), "{size}");
    }
    assert!(refused(&root("--w:1e9px;width:var(--w)")));
    // A negative value makes a difference larger, also next to a larger one.
    assert!(refused(&root("--a:-20000px;width:calc(100px - var(--a))")));
    assert!(refused(&svg("<style>:root{--a:0px}svg{--a:-20000px;width:calc(100px - var(--a))}</style>")));
    assert!(refused(&root("w\\69 dth:1e9px")));
    assert!(refused(&root("a:';';min-height:1e9px")));
    for sheet in ["*{width:1e9px}", ":root{inline-size:1e9px}", "@media all{svg{height:1e9px!important}}"] {
        assert!(refused(&svg(&format!("<style>{sheet}</style>"))), "{sheet}");
    }
    assert!(refused(&svg("<set attributeName=\"width\" to=\"1e9\"/>")));
    assert!(refused(&root(&format!("width:calc({}1px", "(".repeat(100_000)))));
    for size in [
        "calc(100% - 20px)",
        "calc((100% - 20px) * .5)",
        "min(100%,480px)",
        "var(--s,24px)",
        "auto",
        "clamp(1px,50vw,900px)",
    ] {
        clean(&root(&format!("width:{size};height:{size}")));
    }
    clean(&svg("<style>rect{ width:20000px } .wide{ height:99999px }</style>"));
}

// How long a check takes.

/// Writes an input of this many parts.
type Input = fn(usize) -> String;

/// The best of a few runs, so a busy machine does not decide.
fn time(text: &str) -> Duration {
    let run = || {
        let start = Instant::now();
        let _ = svgward::inspect(text);
        start.elapsed()
    };
    (0..5).map(|_| run()).min().unwrap_or_default()
}

#[test]
fn twice_the_input_takes_about_twice_the_time() {
    let inputs: [(&str, Input); 11] = [
        ("instructions", |n| svg(&format!("<text><![CDATA[{}?>]]></text>", "<?xml ".repeat(n)))),
        ("open instructions", |n| svg(&format!("<text><![CDATA[{}]]></text>", "<?xml ".repeat(n)))),
        ("attributes", |n| svg(&format!("<g {}/>", each(0..n, |i| format!("data-{i}=\"1\" "))))),
        ("strings in brackets", |n| svg(&format!("<style>image-set({}{}</style>", "(".repeat(n), "'x'".repeat(n)))),
        ("nested rules", |n| svg(&format!("<style>{}</style>", ".a{fill:url(#a);".repeat(n)))),
        ("open comments", |n| svg(&format!("<style>{}</style>", "/*".repeat(n)))),
        ("quoted urls", |n| svg(&format!("<style>{}</style>", "a{b:url('#a')}".repeat(n)))),
        ("rules for every element", |n| {
            let (rules, paths) = (".a :not(b){fill:url(#p)}".repeat(n), "<path/>".repeat(n));
            svg(&format!("<style>{rules}</style><pattern id=\"p\"/>{paths}"))
        }),
        ("selectors", |n| {
            let (selectors, fills) = (each(0..n, |i| format!(".a{i},")), "fill:url(#p);width:1px;".repeat(n));
            svg(&format!("<style>{selectors}b{{{fills}}}</style><pattern id=\"p\"/>"))
        }),
        ("patterns in a ring", |n| {
            let ring = |i: usize| format!("<pattern id=\"p{i}\"><path fill=\"url(#p{})\"/></pattern>", (i + 1) % n);
            svg(&each(0..n, ring))
        }),
        ("references", |n| svg(&format!("<text>{}</text>", "&#x80;&amp;".repeat(n)))),
    ];
    for (name, input) in inputs {
        let (one, two) = (time(&input(4_000)), time(&input(8_000)));
        // Quadratic would be four times; the constant covers the noise of a fast run.
        assert!(two < one * 3 + Duration::from_millis(20), "{name}: {one:?} then {two:?}");
    }
}
