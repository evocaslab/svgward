//! The behaviour spec: every case in `tests/golden.json` gives exactly the recorded findings, statuses, removals and
//! output. The file was first written from the Python version (B-261129-rust-port), so it also proves parity.
//!
//! A new case: add `{"name": ..., "input": ...}` with any `check` and `fix`, run `just q-golden` (it rewrites the
//! results from this code), and read the diff before committing: a changed line is a behaviour change.

#![expect(clippy::expect_used, reason = "a test fails loudly on a missing or broken golden file")]

use serde::{Deserialize, Serialize};

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/golden.json");

/// Substrings that must not survive `fix` of an attack (the attack corpus carries one of them each).
const MARKERS: [&str; 8] =
    ["alert", "evil.example", "passwd", "lol9", "data:text/html", "data:image/svg+xml", "<!entity", "javascript"];

/// Substrings of the benign logo that `fix` must keep.
const BENIGN_FEATURES: [&str; 10] = [
    "viewBox=\"0 0 64 64\"",
    "role=\"img\"",
    "Example mark",
    "prefers-color-scheme",
    "bg-start",
    "url(#bg-start)",
    "#dot",
    "currentColor",
    "https://example.org/",
    "read by a script",
];

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Golden {
    cases: Vec<Case>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Case {
    name: String,
    input: String,
    check: Check,
    fix: Fix,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Check {
    status: String,
    findings: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Fix {
    status: String,
    removed: Vec<String>,
    output: Option<String>,
    error: Option<String>,
}

fn load() -> Golden {
    let text = std::fs::read_to_string(GOLDEN).expect("tests/golden.json");
    serde_json::from_str(&text).expect("golden JSON")
}

/// The check and fix results of one input, as the command line reports them.
fn run(name: &str, input: &str) -> Case {
    let check = match svgward::inspect(input) {
        Ok(findings) if findings.is_empty() => Check { status: "clean".into(), findings },
        Ok(findings) => Check { status: "findings".into(), findings },
        Err(err) => Check { status: "refused".into(), findings: vec![format!("refused: {err}")] },
    };
    let fix = match svgward::sanitize(input) {
        Ok((output, removed)) => Fix {
            status: if removed.is_empty() { "clean" } else { "fixed" }.into(),
            removed,
            output: Some(output),
            error: None,
        },
        Err(err) => Fix { status: "refused".into(), removed: vec![], output: None, error: Some(err.0) },
    };
    Case { name: name.into(), input: input.into(), check, fix }
}

#[test]
fn every_case_matches_golden() {
    let golden = load();
    assert!(golden.cases.len() >= 60, "the corpus is all there");
    let actual = Golden { cases: golden.cases.iter().map(|c| run(&c.name, &c.input)).collect() };
    if std::env::var_os("SVGWARD_BLESS").is_some() {
        let text = serde_json::to_string_pretty(&actual).expect("serialise") + "\n";
        std::fs::write(GOLDEN, text).expect("write tests/golden.json");
        return;
    }
    let failures: Vec<String> = golden
        .cases
        .iter()
        .zip(&actual.cases)
        .filter(|(want, got)| want != got)
        .map(|(want, got)| {
            format!("{}:\n  got:  {:?} {:?}\n  want: {:?} {:?}", want.name, got.check, got.fix, want.check, want.fix)
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} cases differ (run `just q-golden` if intended):\n{}",
        failures.len(),
        golden.cases.len(),
        failures.join("\n")
    );
}

#[test]
fn fixed_output_is_a_fixed_point() {
    for case in load().cases {
        let Some(output) = case.fix.output else { continue };
        let (again, removed) = svgward::sanitize(&output).expect("fixed output parses");
        // A `&#13;` in text is written back as a raw CR, as ElementTree did; reading it again makes it a LF
        // (B-261201-fix-escape-cr-in-text). Every other output is a fixed point.
        assert!(removed.is_empty(), "{}: second fix removed {removed:?}", case.name);
        assert!(again == output || output.contains('\r'), "{}: fix is not idempotent", case.name);
    }
}

#[test]
fn every_attack_is_found_and_no_marker_survives_fix() {
    let cases = load().cases;
    let attacks: Vec<&Case> = cases.iter().filter(|c| c.name.starts_with("attack:")).collect();
    assert!(attacks.len() >= 20, "the attack corpus is all there");
    for case in attacks {
        assert_ne!(case.check.status, "clean", "{}: attack not found", case.name);
        if let Some(output) = &case.fix.output {
            assert!(!case.fix.removed.is_empty(), "{}: fix removed nothing", case.name);
            let low = output.to_lowercase();
            let left: Vec<&str> = MARKERS.into_iter().filter(|m| low.contains(m)).collect();
            assert!(left.is_empty(), "{}: {left:?} survived fix", case.name);
            assert_eq!(svgward::inspect(output), Ok(vec![]), "{}: fixed output has findings", case.name);
        }
    }
}

#[test]
fn dos_samples_are_refused() {
    for case in load().cases.iter().filter(|c| c.name.starts_with("dos:")) {
        assert_eq!(case.check.status, "refused", "{}", case.name);
        assert_eq!(case.fix.status, "refused", "{}", case.name);
    }
}

#[test]
fn benign_is_clean_and_keeps_every_feature() {
    let case = load().cases.into_iter().find(|c| c.name == "benign").expect("benign case");
    assert_eq!(case.check.status, "clean");
    assert_eq!(case.fix.status, "clean");
    let output = case.fix.output.expect("output");
    let lost: Vec<&str> = BENIGN_FEATURES.into_iter().filter(|f| !output.contains(f)).collect();
    assert!(lost.is_empty(), "lost {lost:?}");
}

#[test]
fn deep_nesting_is_refused_not_a_crash() {
    let depth = svgward::DEPTH_LIMIT + 10;
    let text =
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{}{}</svg>", "<g>".repeat(depth), "</g>".repeat(depth));
    let err = svgward::inspect(&text).expect_err("refused");
    assert!(err.0.starts_with("nesting deeper than"), "{err}");
    let ok = text.replace(&"<g>".repeat(depth), &"<g>".repeat(400)).replace(&"</g>".repeat(depth), &"</g>".repeat(400));
    assert_eq!(svgward::inspect(&ok), Ok(vec![]));
}

#[test]
fn editor_metadata_and_plain_doctype_are_removed() {
    let text = concat!(
        r#"<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "#,
        r#""http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" "#,
        r#"xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" inkscape:version="1.3" viewBox="0 0 1 1">"#,
        r#"<sodipodi:namedview id="nv" inkscape:document-units="mm"/><metadata><rdf:RDF "#,
        r#"xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"/></metadata><path d="M0 0h1v1z"/></svg>"#,
    );
    let findings = svgward::inspect(text).expect("parses");
    assert!(findings.iter().any(|f| f == "doctype"), "{findings:?}");
    assert!(findings.iter().any(|f| f.starts_with("metadata")), "{findings:?}");
    let (clean, _) = svgward::sanitize(text).expect("fixed");
    for gone in ["inkscape", "sodipodi", "DOCTYPE"] {
        assert!(!clean.contains(gone), "{gone} kept: {clean}");
    }
    assert!(clean.contains(r#"d="M0 0h1v1z""#), "{clean}");
}

#[test]
fn data_png_image_is_allowed_and_data_svg_is_not() {
    let ok =
        r#"<svg xmlns="http://www.w3.org/2000/svg"><image href="data:image/png;base64,iVBORw0KGgo=" width="1"/></svg>"#;
    assert_eq!(svgward::inspect(ok), Ok(vec![]));
    let bad = ok.replace("image/png", "image/svg+xml");
    let findings = svgward::inspect(&bad).expect("parses");
    assert!(findings.iter().any(|f| f.contains("data:image/svg+xml")), "{findings:?}");
}
