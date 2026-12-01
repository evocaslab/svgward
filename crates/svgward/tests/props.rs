//! Property test of the sanitiser invariant: for any generated SVG tree mixing allowed parts with scripts, event
//! handlers, external references, entities-free CSS imports and nested `<foreignObject>`, `fix` either refuses or
//! writes a file that `check` finds clean and that keeps none of the dangerous parts.
//!
//! The gate runs the default 256 cases (under a second); `just q-fuzz` runs many more (`PROPTEST_CASES`). A
//! counterexample is saved in `crates/svgward/tests/props.proptest-regressions` and replayed first on every later
//! run: commit that file with the fix. Checked 2026-12-01: a planted bug that lets `onload` through fails this test.
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

const NS: &str = "xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\"";

/// Strings that must never survive `fix`; none of them can come from the safe text or allowed attributes.
const MARKERS: [&str; 8] =
    ["<script", "foreignObject", "<iframe", "onload", "onclick", "javascript:", "@import", "<handler"];

/// An external URL may stay only as a link target (`<a href="https://...">` is navigation, not a fetch; policy.md).
fn external_url_outside_a_link(out: &str) -> bool {
    out.match_indices("evil.example").any(|(i, _)| {
        let tag = out[..i].rfind('<').map_or("", |lt| &out[lt..i]);
        !tag.starts_with("<a ") || tag.contains('>')
    })
}

fn attribute() -> impl Strategy<Value = String> {
    prop_oneof![
        // allowed
        Just("fill=\"red\"".to_owned()),
        Just("width=\"10\"".to_owned()),
        Just("transform=\"translate(1 2)\"".to_owned()),
        // Letters a-h only: random names can never spell a marker.
        "[a-h]{1,8}".prop_map(|id| format!("id=\"{id}\"")),
        "[a-h]{1,8}".prop_map(|id| format!("href=\"#{id}\"")),
        Just("fill=\"url(#grad)\"".to_owned()),
        // dangerous
        Just("onload=\"alert(1)\"".to_owned()),
        Just("onclick=\"alert(1)\"".to_owned()),
        Just("href=\"javascript:alert(1)\"".to_owned()),
        Just("xlink:href=\"https://evil.example/x.svg#a\"".to_owned()),
        Just("href=\"//evil.example/a\"".to_owned()),
        Just("style=\"background:url(https://evil.example/a)\"".to_owned()),
        Just("fill=\"url(https://evil.example/p#a)\"".to_owned()),
        Just("style=\"fill:url( 'javascript:x' )\"".to_owned()),
    ]
}

fn tag() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        Just("g"),
        Just("rect"),
        Just("path"),
        Just("text"),
        Just("a"),
        Just("defs"),
        Just("use"),
        Just("linearGradient"),
        Just("script"),
        Just("foreignObject"),
        Just("iframe"),
        Just("handler"),
        Just("animate"),
        Just("set"),
    ]
}

fn style_element() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("<style>rect { fill: red; }</style>".to_owned()),
        Just("<style>@import url(https://evil.example/a.css);</style>".to_owned()),
        Just("<style>a{background:url(\"https://evil.example/b\")}</style>".to_owned()),
        Just("<style>@\\69mport 'https://evil.example/c.css';</style>".to_owned()),
    ]
}

fn element() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![
        (tag(), prop::collection::vec(attribute(), 0..4)).prop_map(|(t, attrs)| format!("<{t} {}/>", attrs.join(" "))),
        "[a-h ]{0,12}",
        style_element(),
        Just("<!-- note -->".to_owned()),
        Just("<animate attributeName=\"href\" to=\"javascript:alert(1)\"/>".to_owned()),
        Just("<set attributeName=\"onclick\" to=\"alert(1)\"/>".to_owned()),
    ];
    leaf.prop_recursive(5, 48, 4, |inner| {
        (tag(), prop::collection::vec(attribute(), 0..4), prop::collection::vec(inner, 0..4))
            .prop_map(|(t, attrs, children)| format!("<{t} {}>{}</{t}>", attrs.join(" "), children.concat()))
    })
}

fn document() -> impl Strategy<Value = String> {
    (prop::collection::vec(attribute(), 0..3), prop::collection::vec(element(), 0..5))
        .prop_map(|(attrs, body)| format!("<svg {NS} {}>{}</svg>", attrs.join(" "), body.concat()))
}

proptest! {
    // The case count comes from PROPTEST_CASES (default 256); a failure is kept in the file and replayed first.
    #![proptest_config(ProptestConfig {
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct("tests/props.proptest-regressions"))),
        ..ProptestConfig::default()
    })]

    #[test]
    fn fixed_output_is_clean_and_keeps_nothing_dangerous(text in document()) {
        let Ok((out, _removed)) = svgward::sanitize(&text) else { return Ok(()) };
        prop_assert_eq!(svgward::inspect(&out), Ok(vec![]), "fixed output has findings:\n{}", out);
        for marker in MARKERS {
            prop_assert!(!out.contains(marker), "{marker} survived fix:\n{text}\n->\n{out}");
        }
        prop_assert!(!external_url_outside_a_link(&out), "an external fetch survived fix:\n{text}\n->\n{out}");
        let (again, removed) = svgward::sanitize(&out).expect("fixed output parses");
        prop_assert!(removed.is_empty() && again == out, "fix is not idempotent:\n{out}\n->\n{again}");
    }
}
