//! `.pre-commit-hooks.yaml`: the hook a repo adds with a repo URL and a rev. `uvx prek try-repo` installs it from
//! this checkout and runs it on a file with a finding.
#![expect(clippy::expect_used, reason = "a test fails loudly on a missing file or a broken run")]

use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const PREK: &str = "prek@0.6.1";

#[test]
fn prek_try_repo_runs_the_hook() {
    let dir = tempfile::tempdir().expect("tempdir");
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
    std::fs::write(dir.path().join("bad.svg"), svg).expect("write");
    let git = |args: &[&str]| {
        let status = Command::new("git").args(args).current_dir(dir.path()).status().expect("git");
        assert!(status.success(), "git {args:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "bad.svg"]);

    let out = Command::new("uvx")
        .args(["-q", PREK, "try-repo", ROOT, "svgward", "--all-files"])
        .current_dir(dir.path())
        // The test runs inside cargo: the hook's own build must not inherit this build's flags or target.
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .expect("run prek");
    let text = String::from_utf8_lossy(&out.stdout);

    assert!(!out.status.success(), "{text}");
    assert!(text.contains("bad.svg"), "{text}{}", String::from_utf8_lossy(&out.stderr));
}
