//! The class profiles against `tests/profiles.json` (every rule has a passing and a failing sample), and `check`
//! choosing them by `--profile` and by `svgward.toml`.
#![expect(clippy::expect_used, reason = "a test fails loudly on a missing file or a broken run")]

use std::path::Path;
use std::process::Command;

use serde_json::Value;
use svgward::{Options, Profile, check_profile};

#[test]
fn every_profile_case_matches() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/profiles.json");
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("profiles.json")).expect("JSON");
    let mut wrong = Vec::new();
    for case in doc["cases"].as_array().expect("cases") {
        let name = case["name"].as_str().expect("name");
        let profile = Profile::from_name(case["profile"].as_str().expect("profile")).expect("a known profile");
        let file = case["file"].as_str().unwrap_or("sample.svg");
        let options = Options {
            served_as_image: case["served_as_image"].as_bool().unwrap_or(false),
            max_bytes: case["max_bytes"].as_u64().map(|n| usize::try_from(n).expect("size")),
            durations_ms: None,
        };
        let input = case["input"].as_str().expect("input");
        let found = check_profile(input, Path::new(file), profile, &options).expect("parses");
        let expected: Vec<&str> =
            case["findings"].as_array().expect("findings").iter().filter_map(Value::as_str).collect();
        if found != expected {
            wrong.push(format!("{name}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn check_picks_the_profile_by_flag_or_config() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(dir.path().join("icons")).expect("mkdir");
    let bare = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path d="M0 0h8"/></svg>"#;
    std::fs::write(dir.path().join("icons/a.svg"), bare).expect("write");
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_svgward"))
            .args(args)
            .current_dir(dir.path())
            .output()
            .expect("run svgward");
        (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned())
    };
    assert_eq!(run(&["check", "icons/a.svg"]).0, Some(0), "no config: safety only");
    let (code, stdout) = run(&["check", "--profile", "icon", "icons/a.svg"]);
    assert_eq!(code, Some(1));
    assert!(stdout.contains("icons/a.svg: icon: colour does not follow the page"), "{stdout}");

    let config = "[[rules]]\npaths = [\"icons/*.svg\"]\nprofile = \"icon\"\n";
    std::fs::write(dir.path().join("svgward.toml"), config).expect("write");
    let absolute = dir.path().canonicalize().expect("path").join("icons/a.svg");
    for path in ["./icons/a.svg", &absolute.to_string_lossy()] {
        let (code, stdout) = run(&["check", path]);
        assert_eq!(code, Some(1), "{path}: {stdout}");
    }
    assert_eq!(run(&["check", "--profile", "upload", "icons/a.svg"]).0, Some(0), "the flag wins");
    assert_eq!(run(&["check", "--profile", "nope", "icons/a.svg"]).0, Some(2));
    std::fs::write(dir.path().join("svgward.toml"), "[[rules]]\nprofile = 1\n").expect("write");
    assert_eq!(run(&["check", "icons/a.svg"]).0, Some(2));
}
