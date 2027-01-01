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

#[test]
fn polyline_and_polygon_count_points_even_with_an_empty_d() {
    let pts = each(0..60, |n| format!("{n},{n} "));
    for tag in ["polyline", "polygon"] {
        let shape = |n: usize| format!("<{tag} d=\"\" points=\"{pts}\" marker-mid=\"url(#a{n})\"/>");
        let body = each(1..=3, |n| format!("<marker id=\"a{n}\">{}</marker>", shape(n - 1)));
        let doc = svg("", &format!("<marker id=\"a0\"><path/></marker>{body}{}", shape(3)));
        assert!(refused(&doc), "{tag}");
        assert!(svgward::sanitize(&doc).is_err(), "{tag} sanitize");
    }
}

#[test]
fn animation_from_to_by_keep_semicolons_in_ids() {
    for attr in ["from", "to", "by"] {
        let step = |n: usize| format!("<g><animate attributeName=\"fill\" {attr}=\"url(#a;{n})\"/><path/></g>");
        let body = each(1..=6, |n| format!("<pattern id=\"a;{n}\">{}</pattern>", step(n - 1).repeat(10)));
        let doc = svg("", &format!("<pattern id=\"a;0\"><path/></pattern>{body}{}", step(6)));
        assert!(refused(&doc), "{attr}");
        assert!(svgward::sanitize(&doc).is_err(), "{attr} sanitize");
    }
    let step = |n: usize| format!("<g><animate attributeName=\"fill\" values=\"none;url(#a{n})\"/><path/></g>");
    let body = each(1..=6, |n| format!("<pattern id=\"a{n}\">{}</pattern>", step(n - 1).repeat(10)));
    assert!(refused(&svg("", &format!("<pattern id=\"a0\"><path/></pattern>{body}{}", step(6)))));
}

#[test]
fn a_cyclic_pattern_clique_is_refused_within_the_step_budget() {
    let clique = each(0..20, |i| {
        let fills = each((0..20).filter(|&j| j != i), |j| format!("fill:url(#p{j});"));
        format!("<pattern id=\"p{i}\" style=\"{fills}\"><rect/></pattern>")
    });
    let err = svgward::inspect(&svg("", &clique)).expect_err("refused");
    assert_eq!(err.0, "patterns, masks, clip paths and markers expand to over 1000000 elements");
}

#[test]
fn too_many_inherited_links_in_links_above_are_refused() {
    // 200 nested painted groups over 1,300 patterns give 260,000 inherited links in a small file.
    let open = "<g fill=\"url(#p)\">".repeat(200);
    let patterns = "<pattern/>".repeat(1_300);
    let close = "</g>".repeat(200);
    let body = format!("<pattern id=\"p\"/>{open}{patterns}{close}");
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
fn an_animation_that_adds_to_the_root_size_is_refused() {
    for parts in [
        "by=\"1\"",
        "from=\"1\" by=\"1\"",
        "to=\"1\" additive=\"sum\"",
        "values=\"0;1\" additive=\"sum\"",
        "from=\"0\" to=\"1\" accumulate=\"sum\" repeatCount=\"9\"",
        "values=\"0;1\" accumulate=\" SUM \" repeatCount=\"9\"",
    ] {
        for name in ["width", "height"] {
            let animate = format!("<animate attributeName=\"{name}\" {parts}/>");
            assert!(refused(&svg("width=\"1\" height=\"1\"", &animate)), "{name} {parts}");
            let linked = format!("<g><animate href=\"#r\" attributeName=\"{name}\" {parts}/></g>");
            assert!(refused(&svg("id=\"r\"", &linked)), "linked {name} {parts}");
        }
    }
    let frames = "@keyframes k{to{width:1px}}";
    for composition in ["add", "accumulate", "replace, ADD", "var(--c)", "add !important"] {
        let rule = format!("animation-composition:{composition}");
        for doc in [
            svg(&format!("style=\"{rule}\""), &format!("<style>{frames}</style>")),
            svg("", &format!("<style>svg{{{rule}}} {frames}</style>")),
            svg("", &format!("<style>@keyframes k{{to{{width:1px;{rule}}}}}</style>")),
        ] {
            assert!(refused(&doc), "{composition}: {doc}");
        }
    }
}

#[test]
fn an_animation_that_adds_to_no_root_size_is_accepted() {
    for body in [
        "<animate attributeName=\"opacity\" by=\"1\" additive=\"sum\" accumulate=\"sum\" repeatCount=\"9\"/>",
        "<rect><animate attributeName=\"width\" by=\"1\" additive=\"sum\"/></rect>",
        "<animate attributeName=\"width\" from=\"1\" to=\"9\" additive=\"replace\" accumulate=\"none\"/>",
        "<animate attributeName=\"height\" values=\"1;9\" repeatCount=\"9\"/>",
        "<style>svg{animation-composition:add} @keyframes k{to{opacity:0}}</style>",
        "<style>svg{animation-composition:replace} @keyframes k{to{width:9px}}</style>",
        "<style>rect{animation-composition:add} @keyframes k{to{width:9px}}</style>",
    ] {
        assert_eq!(svgward::inspect(&svg("", body)), Ok(vec![]), "{body}");
    }
}

#[test]
fn an_overshooting_easing_on_a_root_size_is_refused() {
    let frames = "@keyframes k{to{width:9px}}";
    for easing in [
        "cubic-bezier(0, 2, 1, 1)",
        "CUBIC-BEZIER(0,0,1,-0.5)",
        "cubic-bezier(0, var(--y), 1, 1)",
        "cubic-bezier(var(--all))",
        "linear(0, 1.5, 1)",
        "linear(0, -.5 50%, 1)",
        "linear(0 50%, 1)",
        "linear(0, 1 50%)",
        r"\63 ubic-bezier(0, 2, 1, 1)",
    ] {
        for body in [
            format!("<style>svg{{animation:k 1s {easing}}} {frames}</style>"),
            format!("<style>svg{{--e:{easing};animation:k 1s var(--e)}} {frames}</style>"),
            format!("<style>@keyframes k{{from{{animation-timing-function:{easing}}}to{{width:9px}}}}</style>"),
            format!("<style>svg{{transition:width 1s {easing}}} svg:hover{{width:9px}}</style>"),
            format!("<style>svg{{transition:width 1s {easing}}}</style><animate attributeName=\"width\" to=\"9\"/>"),
        ] {
            assert!(refused(&svg("width=\"1\"", &body)), "{body}");
        }
    }
    let attrs = "style=\"width:var(--w);transition:all 1s cubic-bezier(0,2,1,1)\"";
    assert!(refused(&svg(attrs, "")));
}

#[test]
fn ordinary_easing_and_overshoot_on_no_root_size_are_accepted() {
    for body in [
        "<style>svg{animation:k 1s cubic-bezier(.4, 0, .2, 1)} @keyframes k{to{width:9px}}</style>",
        "<style>svg{animation:k 1s cubic-bezier(.4, 0, .2, 1), k 2s ease-in-out} @keyframes k{to{width:9px}}</style>",
        "<style>svg{animation:k 1s linear(0, .5 25% 75%, 1)} @keyframes k{to{width:9px}}</style>",
        "<style>svg{animation:k 1s linear(0 0%, 1 100%)} @keyframes k{to{width:9px}}</style>",
        "<style>rect{animation:k 1s cubic-bezier(.3, 2, .6, 1)} @keyframes k{to{transform:scale(1.1)}}</style>",
        "<style>rect{transition:all 1s cubic-bezier(0, 2, 1, 1)} svg{width:9px}</style>",
        "<style>svg{width:9px;--icon:\"\\f101\"}</style>",
    ] {
        assert_eq!(svgward::inspect(&svg("width=\"1\"", body)), Ok(vec![]), "{body}");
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
