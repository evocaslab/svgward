//! The parity test: every entry of `tests/golden.json` (written from the Python version by `tests/golden.py`) gives
//! the same findings, statuses and output here. A parse error's text is the parser's own, so for those only the
//! `does not parse:` prefix is compared.

#![expect(clippy::expect_used, reason = "a test fails loudly on a missing or broken golden file")]

use serde_json::Value;

fn cases() -> Vec<Value> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/golden.json");
    let text = std::fs::read_to_string(path).expect("tests/golden.json");
    let doc: Value = serde_json::from_str(&text).expect("golden JSON");
    doc["cases"].as_array().expect("cases").clone()
}

fn same_reason(expected: &str, actual: &str) -> bool {
    const PARSE: &str = "does not parse:";
    if let Some(i) = expected.find(PARSE) {
        return actual.get(..i + PARSE.len()) == Some(&expected[..i + PARSE.len()]);
    }
    expected == actual
}

#[test]
fn every_corpus_entry_matches_the_python_version() {
    let mut failures = Vec::new();
    let cases = cases();
    assert!(cases.len() >= 60, "the corpus is all there");
    for case in &cases {
        let name = case["name"].as_str().expect("name");
        let input = case["input"].as_str().expect("input");

        let (status, findings) = match svgward::inspect(input) {
            Ok(f) if f.is_empty() => ("clean", f),
            Ok(f) => ("findings", f),
            Err(err) => ("refused", vec![format!("refused: {err}")]),
        };
        let want: Vec<&str> =
            case["check"]["findings"].as_array().expect("findings").iter().filter_map(Value::as_str).collect();
        let same = findings.len() == want.len() && findings.iter().zip(&want).all(|(a, b)| same_reason(b, a));
        if status != case["check"]["status"] || !same {
            failures.push(format!("{name} check: {status} {findings:?}\n  want: {} {want:?}", case["check"]["status"]));
        }

        let fix = &case["fix"];
        match svgward::sanitize(input) {
            Ok((output, removed)) => {
                let status = if removed.is_empty() { "clean" } else { "fixed" };
                if status != fix["status"] || fix["output"].as_str() != Some(output.as_str()) {
                    failures.push(format!("{name} fix: {status}\n  got:  {output:?}\n  want: {}", fix["output"]));
                }
                // A `&#13;` in text is written back as a raw CR, as ElementTree did; reading it again makes it a LF
                // (B-261201-fix-escape-cr-in-text). Every other output is a fixed point.
                let (again, removed_again) = svgward::sanitize(&output).expect("fixed output parses");
                if (again != output && !output.contains('\r')) || !removed_again.is_empty() {
                    failures.push(format!("{name} fix is not idempotent: {removed_again:?}"));
                }
            }
            Err(err) => {
                let want = fix["error"].as_str().unwrap_or_default();
                if fix["status"] != "refused" || !same_reason(want, &err.0) {
                    failures.push(format!("{name} fix: refused {err}\n  want: {} {want}", fix["status"]));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} of {} cases differ:\n{}", failures.len(), cases.len(), failures.join("\n"));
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
