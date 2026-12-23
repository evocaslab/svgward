//! `.pre-commit-hooks.yaml`: the hook a repo adds with a repo URL and a rev. `uvx prek try-repo` installs it from
//! this checkout and runs it on a file with a finding.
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
        // The hook installs with the release profile (LTO, one codegen unit). This test checks that it installs and
        // finds, not how fast it runs: a cheap profile builds it several times faster. release.yml builds the real one.
        .env("CARGO_PROFILE_RELEASE_LTO", "off")
        .env("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "256")
        .env("CARGO_PROFILE_RELEASE_OPT_LEVEL", "0")
        .output()
        .expect("run prek");
    let text = String::from_utf8_lossy(&out.stdout);

    assert!(!out.status.success(), "{text}");
    assert!(text.contains("bad.svg"), "{text}{}", String::from_utf8_lossy(&out.stderr));
}
