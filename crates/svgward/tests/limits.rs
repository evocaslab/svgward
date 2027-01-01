//! What a small file may cost a browser: the expansion of references and the canvas size.

fn refused(text: &str) -> bool {
    svgward::inspect(text).is_err()
}

fn svg(attrs: &str, body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" {attrs}>{body}</svg>")
}

/// Six levels of ten references, each to the level below; `item` writes one reference, `wrap` one level.
fn levels(item: impl Fn(usize) -> String, wrap: impl Fn(usize, &str) -> String) -> String {
    let body = each(1..=6, |level| wrap(level, &item(level - 1).repeat(10)));
    wrap(0, "<rect width=\"1\" height=\"1\"/>") + &body + &item(6)
}

fn each(range: impl Iterator<Item = usize>, item: impl Fn(usize) -> String) -> String {
    range.map(item).collect::<Vec<_>>().concat()
}

fn group(level: usize, body: &str) -> String {
    format!("<g id=\"a{level}\">{body}</g>")
}

#[test]
fn a_use_bomb_is_seen_behind_a_second_id_and_an_encoded_fragment() {
    let plain = levels(|n| format!("<use href=\"#a{n}\"/>"), group);
    assert!(refused(&svg("", &plain)));
    let decoys = each(0..=6, |n| format!("<g id=\"a{n}\"/>"));
    assert!(refused(&svg("", &format!("{plain}{decoys}"))), "the first element with an id is the target");
    assert!(refused(&svg("", &levels(|n| format!("<use href=\"#%61{n}\"/>"), group))));
    assert!(refused(&svg("", &levels(|n| format!("<use href=\"#&#10;a{n}\"/>"), group))));
}

#[test]
fn nested_patterns_masks_and_markers_are_counted() {
    for (tag, attr) in [
        ("pattern", "fill=\"url(#aN)\""),
        ("pattern", "fill=\"url( '#\\61 N' )\""),
        ("pattern", "style=\"stroke:url(#%61N)\""),
        ("mask", "mask=\"url(#aN)\""),
        ("clipPath", "clip-path=\"url(#aN)\""),
        ("marker", "marker-end=\"url(#aN)\""),
    ] {
        let wrap = |level: usize, body: &str| format!("<{tag} id=\"a{level}\">{body}</{tag}>");
        let bomb = levels(|n| format!("<path {}/>", attr.replace('N', &n.to_string())), wrap);
        assert!(refused(&svg("", &bomb)), "{tag} {attr}");
    }
    // The reference is inherited by ten elements below it.
    let inherited =
        each(1..=6, |n| format!("<pattern id=\"a{n}\" fill=\"url(#a{})\">{}</pattern>", n - 1, "<path/>".repeat(10)));
    assert!(refused(&svg("", &format!("<pattern id=\"a0\"><path/></pattern>{inherited}<path fill=\"url(#a6)\"/>"))));
}

#[test]
fn long_reference_chains_and_deep_files_are_refused_not_a_crash() {
    let chain = each(0..60_000, |n| format!("<use id=\"a{n}\" href=\"#a{}\"/>", n + 1));
    assert!(refused(&svg("", &chain)));
    let chain = each(0..9_000, |n| format!("<use id=\"a{n}\" href=\"#a{}\"/>", n + 1));
    assert!(refused(&svg("", &chain)));
}

#[test]
fn a_large_ordinary_drawing_is_accepted() {
    let defs = concat!(
        r##"<defs><linearGradient id="g"><stop offset="0"/><stop offset="1"/></linearGradient>"##,
        r##"<pattern id="p" fill="url(#g)"><path/><path/><path/></pattern><pattern id="q" href="#p"/>"##,
        r##"<mask id="m"><rect fill="url(#g)"/></mask><clipPath id="c"><rect/></clipPath>"##,
        r##"<marker id="k"><path/></marker></defs>"##,
    );
    let shape = "<path fill=\"url(#q)\" stroke=\"url(#g)\" mask=\"url(#m)\" marker-end=\"url(#k)\"/>";
    let body = format!("{defs}<g clip-path=\"url(#c)\">{}</g>", shape.repeat(5_000));
    assert_eq!(svgward::inspect(&svg("", &body)), Ok(vec![]));
}

#[test]
fn a_file_of_too_many_plain_elements_is_refused() {
    // The root counts: `USE_LIMIT - 1` groups are the largest file that passes.
    let plain = |groups: usize| svgward::inspect(&svg("", &"<g/>".repeat(groups)));
    assert_eq!(plain(svgward::USE_LIMIT - 1), Ok(vec![]));
    assert_eq!(plain(svgward::USE_LIMIT).expect_err("refused").0, "holds over 10000 elements");
}

#[test]
fn too_many_references_from_a_sheet_are_refused() {
    // 100 references for each of 2,501 groups, in a file far under the element limit.
    let sheet = format!("<style>g{{{}}}</style>", "fill:url(#p);".repeat(100));
    let body = format!("{sheet}<pattern id=\"p\"/>{}", "<g/>".repeat(2_501));
    let err = svgward::inspect(&svg("", &body)).expect_err("refused");
    assert_eq!(err.0, "over 250000 references to patterns, masks, clip paths and markers");
}

/// An escape could spell a digit or a function name, so a size with one is not read as a small or unknown word.
#[test]
fn an_escaped_root_size_is_refused() {
    for attrs in ["width=\"\\39 9999px\"", "style=\"width:\\39 9999px\"", "height=\"c\\61 lc(99999px)\""] {
        assert!(refused(&svg(attrs, "")), "{attrs}");
    }
}

#[test]
fn the_canvas_size_is_read_in_every_unit() {
    for size in ["1e9", "99999cm", "+2e4px", "20000.", "6000MM ", "200in", "1e999", "2000em", "99999%", "20000pt"] {
        assert!(refused(&svg(&format!("width=\"{size}\""), "")), "{size}");
        assert!(refused(&svg(&format!("style=\"fill:red; height : {size}!important\""), "")), "style {size}");
    }
    for size in ["100%", "210mm", "1e3", "16384px", "11in", "auto", "-5", ".5em", ""] {
        assert_eq!(svgward::inspect(&svg(&format!("width=\"{size}\" height=\"{size}\""), "")), Ok(vec![]), "{size}");
        assert_eq!(svgward::inspect(&svg(&format!("style=\"width:{size}\""), "")), Ok(vec![]), "{size}");
    }
}
