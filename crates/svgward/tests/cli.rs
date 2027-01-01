//! The command line: exit codes, refusals, `--out`, `--optimize` and the `--json` contract. Inputs are cases of
//! `tests/golden.json`.
#![expect(clippy::expect_used, reason = "a test fails loudly on a missing file or a broken run")]

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn corpus(name: &str) -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/golden.json");
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("golden.json")).expect("JSON");
    let case = doc["cases"].as_array().expect("cases").iter().find(|c| c["name"] == name).expect("corpus entry");
    case["input"].as_str().expect("input").to_owned()
}

fn write(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("write");
    path.to_string_lossy().into_owned()
}

fn run(args: &[&str]) -> (i32, String, Output) {
    let out = Command::new(env!("CARGO_BIN_EXE_svgward")).args(args).output().expect("run svgward");
    (out.status.code().expect("exit code"), String::from_utf8_lossy(&out.stdout).into_owned(), out)
}

#[test]
fn check_exit_codes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let good = write(dir.path(), "good.svg", &corpus("benign"));
    let bad = write(dir.path(), "bad.svg", &corpus("attack:script"));
    assert_eq!(run(&["check", &good]).0, 0);
    let (code, stdout, _) = run(&["check", &good, &bad]);
    assert_eq!(code, 1);
    assert!(stdout.contains(&format!("{bad}: element <script>")), "{stdout}");
    assert!(stdout.contains("2 files, 1 with findings"), "{stdout}");
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(run(&["check"]).0, 2);
    assert_eq!(run(&["check", "--nope", "x.svg"]).0, 2);
}

#[test]
fn an_unreadable_input_exits_2() {
    let dir = tempfile::tempdir().expect("tempdir");
    let good = write(dir.path(), "good.svg", &corpus("benign"));
    let bad = write(dir.path(), "bad.svg", &corpus("attack:script"));
    let missing = dir.path().join("missing.svg").to_string_lossy().into_owned();
    let folder = dir.path().to_string_lossy().into_owned();
    for command in [&["check"][..], &["fix"], &["fix", "--dry-run"], &["theme", "--map", "#111=#eee"]] {
        for input in [&missing, &folder] {
            let (code, stdout, _) = run(&[command, &[input.as_str()]].concat());
            assert_eq!(code, 2, "{command:?} {input}: {stdout}");
            assert!(stdout.contains("refused: unreadable:"), "{stdout}");
        }
        // 2 wins over a finding, whatever the order, and the other files are still handled
        for files in [[&missing, &bad, &good], [&bad, &good, &missing]] {
            let files = files.map(String::as_str);
            let (code, stdout, _) = run(&[command, &["--json"], &files].concat());
            assert_eq!(code, 2, "{command:?}: {stdout}");
            let doc: Value = serde_json::from_str(&stdout).expect("JSON");
            assert_eq!(doc["files"].as_array().expect("files").len(), 3, "{stdout}");
        }
        write(dir.path(), "bad.svg", &corpus("attack:script")); // `fix` cleaned it
    }
}

#[test]
fn a_file_that_is_read_and_refused_exits_1() {
    let dir = tempfile::tempdir().expect("tempdir");
    let latin = dir.path().join("latin.svg");
    std::fs::write(&latin, b"<svg>\xff</svg>").expect("write");
    let latin = latin.to_string_lossy().into_owned();
    for command in [&["check"][..], &["fix"], &["theme", "--map", "#111=#eee"]] {
        let (code, stdout, _) = run(&[command, &[latin.as_str()]].concat());
        assert_eq!(code, 1, "{command:?}: {stdout}");
    }
}

#[test]
fn fix_refuses_and_leaves_the_file_unchanged() {
    let dir = tempfile::tempdir().expect("tempdir");
    let text = corpus("attack:xxe");
    let xxe = write(dir.path(), "xxe.svg", &text);
    let (code, stdout, _) = run(&["fix", &xxe]);
    assert_eq!(code, 1);
    assert!(stdout.contains("refused: entity declaration"), "{stdout}");
    assert_eq!(std::fs::read_to_string(&xxe).expect("read"), text);
}

#[test]
fn fix_in_place_replaces_the_file_instead_of_rewriting_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    let text = corpus("attack:onload");
    let src = write(dir.path(), "in.svg", &text);
    // a second name for the old content: a write in place would change it too
    let kept = dir.path().join("kept.svg");
    std::fs::hard_link(&src, &kept).expect("hard link");
    assert_eq!(run(&["fix", &src]).0, 0);
    assert!(!std::fs::read_to_string(&src).expect("src").contains("onload"));
    assert_eq!(std::fs::read_to_string(&kept).expect("kept"), text);
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 2, "a temporary file is left");
}

#[cfg(unix)]
#[test]
fn fix_through_a_link_replaces_the_linked_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let real = write(dir.path(), "real.svg", &corpus("attack:onload"));
    let link = dir.path().join("link.svg");
    std::os::unix::fs::symlink(&real, &link).expect("symlink");
    assert_eq!(run(&["fix", &link.to_string_lossy()]).0, 0);
    assert!(link.symlink_metadata().expect("link").is_symlink());
    assert!(!std::fs::read_to_string(&real).expect("real").contains("onload"));
}

#[cfg(unix)]
#[test]
fn fix_out_through_a_dangling_link_writes_the_target() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = write(dir.path(), "in.svg", &corpus("attack:onload"));
    let target = dir.path().join("target.svg");
    let link = dir.path().join("link.svg");
    std::os::unix::fs::symlink(&target, &link).expect("symlink");
    let (code, stdout, _) = run(&["fix", &src, "--out", &link.to_string_lossy()]);
    assert_eq!(code, 0, "{stdout}");
    assert!(link.symlink_metadata().expect("link").is_symlink());
    let written = std::fs::read_to_string(&target).expect("target");
    assert!(!written.contains("onload"), "{written}");
    assert_eq!(run(&["check", &target.to_string_lossy()]).0, 0);
}

#[test]
fn a_failed_svgo_leaves_the_file_and_no_copy() {
    let dir = tempfile::tempdir().expect("tempdir");
    let text = corpus("attack:onload");
    let src = write(dir.path(), "in.svg", &text);
    let failing = write(dir.path(), "fail.sh", "for a; do out=$a; done\n: > \"$out\"\nexit 3\n");
    assert_eq!(run(&["fix", &src, "--optimize", "--svgo", &format!("sh {failing}")]).0, 1);
    assert_eq!(std::fs::read_to_string(&src).expect("src"), text);
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 2, "the copy is left");
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_not_writable_is_named() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().expect("tempdir");
    let src = write(dir.path(), "in.svg", &corpus("attack:onload"));
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o500)).expect("chmod");
    let (code, stdout, _) = run(&["fix", &src]);
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).expect("chmod");
    assert_eq!(code, 1);
    assert!(stdout.contains("cannot create a file in the folder") && stdout.contains("--out"), "{stdout}");
}

// A rename over a read-only file would succeed in a writable folder, so the file's own mode has to be honoured.
#[cfg(unix)]
#[test]
fn fix_on_a_read_only_file_is_refused() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().expect("tempdir");
    let text = corpus("attack:onload");
    let src = write(dir.path(), "in.svg", &text);
    std::fs::set_permissions(&src, std::fs::Permissions::from_mode(0o444)).expect("chmod");
    let (code, stdout, _) = run(&["fix", &src]);
    assert_eq!(code, 1, "{stdout}");
    assert!(stdout.contains("refused: unwritable:"), "{stdout}");
    assert_eq!(std::fs::read_to_string(&src).expect("src"), text);
    assert_eq!(std::fs::metadata(&src).expect("meta").permissions().mode() & 0o777, 0o444);
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 1, "a temporary file is left");
}

#[test]
fn fix_writes_out() {
    let dir = tempfile::tempdir().expect("tempdir");
    let text = corpus("attack:onload");
    let src = write(dir.path(), "in.svg", &text);
    let other = write(dir.path(), "other.svg", &corpus("benign"));
    let out = dir.path().join("out.svg").to_string_lossy().into_owned();
    let (code, stdout, _) = run(&["fix", &src, "--out", &out]);
    assert_eq!(code, 0, "{stdout}");
    assert!(!std::fs::read_to_string(&out).expect("out").contains("onload"));
    assert_eq!(std::fs::read_to_string(&src).expect("src"), text);
    let (code, _, output) = run(&["fix", &src, &other, "--out", &out]);
    assert_eq!(code, 2);
    assert!(String::from_utf8_lossy(&output.stderr).contains("--out takes exactly one file"));
}

#[test]
fn a_svgo_that_cannot_start_is_refused_and_leaves_no_copy() {
    let dir = tempfile::tempdir().expect("tempdir");
    let text = corpus("attack:onload");
    let src = write(dir.path(), "in.svg", &text);
    let (code, stdout, _) = run(&["fix", &src, "--optimize", "--svgo", "svgward-test-no-such-program"]);
    assert_eq!(code, 1, "{stdout}");
    assert!(stdout.contains("refused: svgo failed:"), "{stdout}");
    assert_eq!(std::fs::read_to_string(&src).expect("src"), text);
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 1, "the copy is left");
}

#[test]
fn fix_optimize_out_without_file_name_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let text = corpus("attack:onload");
    let src = write(dir.path(), "in.svg", &text);
    let (code, stdout, _) = run(&["fix", &src, "--optimize", "--out", "."]);
    assert_eq!(code, 1, "{stdout}");
    assert!(stdout.contains("refused: unwritable:"), "{stdout}");
    assert_eq!(std::fs::read_to_string(&src).expect("src"), text);
}

#[test]
fn optimize_runs_the_command_and_checks_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = write(dir.path(), "in.svg", &corpus("attack:onload"));
    // A fake svgo that writes a script back: the second check must refuse it.
    let fake = write(
        dir.path(),
        "fake_svgo.sh",
        "for a; do out=$a; done\nprintf '%s' '<svg xmlns=\"http://www.w3.org/2000/svg\"><script>x</script></svg>' > \"$out\"\n",
    );
    let (code, stdout, _) = run(&["fix", &src, "--optimize", "--svgo", &format!("sh {fake}")]);
    assert_eq!(code, 1);
    assert!(stdout.contains("svgo output has findings: ['element <script>']"), "{stdout}");
    let failing = write(dir.path(), "fail.sh", "echo broken >&2\nexit 3\n");
    let (code, stdout, _) = run(&["fix", &src, "--optimize", "--svgo", &format!("sh {failing}")]);
    assert_eq!(code, 1);
    assert!(stdout.contains("refused: svgo failed: broken"), "{stdout}");
}

#[test]
fn optimize_defaults_to_plain_svgo() {
    let (code, stdout, _) = run(&["fix", "--help"]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("[default: svgo]"), "{stdout}");
    assert!(!stdout.contains("svgo.config.mjs"), "{stdout}");
}

#[cfg(unix)]
#[test]
fn optimize_runs_plain_svgo_without_a_config_flag() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().expect("tempdir");
    let src = write(dir.path(), "in.svg", &corpus("attack:onload"));
    let svgo = dir.path().join("svgo");
    let script = concat!(
        "#!/bin/sh\n",
        "if [ \"$#\" -ne 3 ] || [ \"$2\" != \"-o\" ] || [ ! -f \"$1\" ]; then\n",
        "  echo \"unexpected args: $*\" >&2\n",
        "  exit 2\n",
        "fi\n",
    );
    std::fs::write(&svgo, script).expect("write");
    std::fs::set_permissions(&svgo, std::fs::Permissions::from_mode(0o700)).expect("chmod");
    let mut entries = vec![dir.path().to_path_buf()];
    if let Some(existing) = std::env::var_os("PATH") {
        entries.extend(std::env::split_paths(&existing));
    }
    let path = std::env::join_paths(entries).expect("PATH");
    let out = Command::new(env!("CARGO_BIN_EXE_svgward"))
        .args(["fix", &src, "--optimize"])
        .env("PATH", path)
        .output()
        .expect("run svgward");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}");
    assert!(!std::fs::read_to_string(&src).expect("read").contains("onload"));
}

#[test]
fn check_json_contract() {
    let dir = tempfile::tempdir().expect("tempdir");
    let good = write(dir.path(), "good.svg", &corpus("benign"));
    let bad = write(dir.path(), "bad.svg", &corpus("attack:script"));
    let xxe = write(dir.path(), "xxe.svg", &corpus("attack:xxe"));
    let (code, stdout, _) = run(&["check", "--json", &good, &bad, &xxe]);
    assert_eq!(code, 1);
    let data: Value = serde_json::from_str(&stdout).expect("JSON");
    assert_eq!(data["schema_version"], 1);
    assert_eq!(data["command"], "check");
    assert_eq!(data["files"][0], serde_json::json!({"path": good, "status": "clean", "findings": []}));
    assert_eq!(data["files"][1]["status"], "findings");
    assert!(data["files"][1]["findings"].as_array().expect("list").contains(&Value::from("element <script>")));
    assert_eq!(data["files"][2]["status"], "refused");
    assert_eq!(data["summary"], serde_json::json!({"files": 3, "with_findings": 2}));
    assert!(stdout.starts_with("{\n  \"schema_version\": 1,\n  \"command\": \"check\",\n"), "key order: {stdout}");
}

#[test]
fn fix_json_contract() {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = write(dir.path(), "in.svg", &corpus("attack:onload"));
    let clean = write(dir.path(), "clean.svg", &corpus("benign"));
    let (code, stdout, _) = run(&["fix", "--json", &src, &clean]);
    assert_eq!(code, 0, "{stdout}");
    let data: Value = serde_json::from_str(&stdout).expect("JSON");
    assert_eq!(data["command"], "fix");
    assert_eq!(data["files"][0]["status"], "fixed");
    assert_eq!(data["files"][1], serde_json::json!({"path": clean, "status": "clean", "removed": [], "error": null}));
    assert_eq!(data["summary"], serde_json::json!({"files": 2, "refused": 0, "dry_run": false}));
}

#[test]
fn fix_dry_run_reports_and_writes_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let text = corpus("attack:onload");
    let src = write(dir.path(), "in.svg", &text);
    let dst = dir.path().join("out.svg");
    let dst = dst.to_string_lossy();
    let (code, stdout, _) = run(&["fix", "--dry-run", &src]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains(&format!("{src}: would fix, remove 1")), "{stdout}");
    let (code, stdout, _) = run(&["fix", "--dry-run", "--json", &src, "--out", &dst]);
    assert_eq!(code, 0, "{stdout}");
    let data: Value = serde_json::from_str(&stdout).expect("JSON");
    assert_eq!(data["files"][0]["status"], "fixed");
    assert_eq!(data["files"][0]["removed"].as_array().map(Vec::len), Some(1));
    assert_eq!(data["summary"]["dry_run"], true);
    assert_eq!(std::fs::read_to_string(&src).expect("read"), text);
    assert!(!dir.path().join("out.svg").exists());
    assert_eq!(run(&["fix", "--dry-run", "--optimize", &src]).0, 2);
}

#[test]
fn version_carries_the_build_stamp() {
    let (code, stdout, _) = run(&["--version"]);
    assert_eq!(code, 0);
    let prefix = format!("svgward {} (", env!("CARGO_PKG_VERSION"));
    let sha =
        stdout.trim_end().strip_prefix(&prefix).and_then(|rest| rest.strip_suffix(", package evocaslab-svgward)"));
    let sha = sha.unwrap_or_else(|| panic!("no stamp: {stdout}"));
    assert!(sha == "unknown" || (sha.len() >= 12 && sha.bytes().all(|b| b.is_ascii_hexdigit())), "{sha}");
}

#[test]
fn agent_help_names_the_contract() {
    let (code, stdout, _) = run(&["agent-help"]);
    assert_eq!(code, 0);
    for word in ["check", "fix", "theme", "--map", "--json", "--dry-run", "schema_version", "Exit codes"] {
        assert!(stdout.contains(word), "{word}");
    }
    assert!(stdout.lines().count() < 150, "agent-help is a short page");
}

/// The skill ships the page as `skills/svgward/references/agent-help.txt`; `SVGWARD_BLESS=1` (`just q-golden`) rewrites it.
#[test]
fn skill_reference_is_the_agent_help_page() {
    let (_, stdout, _) = run(&["agent-help"]);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../skills/svgward/references/agent-help.txt");
    if std::env::var_os("SVGWARD_BLESS").is_some() {
        std::fs::write(path, &stdout).expect("write the reference");
    }
    let saved = std::fs::read_to_string(path).expect("references/agent-help.txt (run just q-golden)");
    assert_eq!(saved, stdout, "skills/svgward/references/agent-help.txt is stale: run just q-golden");
}

#[test]
fn theme_media_and_replace_pass_check() {
    let dir = tempfile::tempdir().expect("tempdir");
    let two_colour = concat!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">"##,
        r##"<rect width="64" height="64" fill="#ffffff" />"##,
        r##"<path d="M8 8h48v48H8z" fill="#111111" /></svg>"##,
    );
    let src = write(dir.path(), "logo.svg", two_colour);
    let media_out = dir.path().join("logo-media.svg").to_string_lossy().into_owned();
    let args = ["theme", &src, "--map", "#ffffff=#111111", "--map", "#111111=#eeeeee", "--out", &media_out];
    let (code, stdout, _) = run(&args);
    assert_eq!(code, 0, "{stdout}");
    assert_eq!(run(&["check", &media_out]).0, 0);
    assert_eq!(std::fs::read_to_string(&media_out).expect("media"), corpus("theme:prefers-color-scheme-dark"));

    let replace_out = dir.path().join("logo-current.svg").to_string_lossy().into_owned();
    let (code, stdout, _) = run(&["theme", &src, "--map", "#111111=currentColor", "--replace", "--out", &replace_out]);
    assert_eq!(code, 0, "{stdout}");
    assert_eq!(run(&["check", &replace_out]).0, 0);
    assert_eq!(std::fs::read_to_string(&replace_out).expect("replace"), corpus("theme:current-color"));
}

/// Both rules have the same specificity, so the later one wins.
#[test]
fn theme_dark_rules_come_after_the_files_own_style() {
    let dir = tempfile::tempdir().expect("tempdir");
    let styled = concat!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><style>.icon{fill:#111111}</style>"##,
        r##"<rect class="icon" width="64" height="64" fill="#111111" /></svg>"##,
    );
    let src = write(dir.path(), "logo.svg", styled);
    let out = dir.path().join("logo-dark.svg").to_string_lossy().into_owned();
    let (code, stdout, _) = run(&["theme", &src, "--map", "#111111=#eeeeee", "--out", &out]);
    assert_eq!(code, 0, "{stdout}");
    let themed = std::fs::read_to_string(&out).expect("themed");
    let own = themed.find(".icon{fill:#111111}").expect("the file's rule");
    assert!(themed.find("prefers-color-scheme").expect("the dark rules") > own, "{themed}");
}

#[test]
fn theme_json_dry_run_and_usage_errors() {
    let dir = tempfile::tempdir().expect("tempdir");
    let two_colour = concat!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">"##,
        r##"<rect width="64" height="64" fill="#ffffff" />"##,
        r##"<path d="M8 8h48v48H8z" fill="#111111" /></svg>"##,
    );
    let src = write(dir.path(), "logo.svg", two_colour);
    let (code, stdout, _) = run(&["theme", "--dry-run", "--json", &src, "--map", "#111=#eee"]);
    assert_eq!(code, 0, "{stdout}");
    let data: Value = serde_json::from_str(&stdout).expect("JSON");
    assert_eq!(data["schema_version"], 1);
    assert_eq!(data["command"], "theme");
    assert_eq!(data["files"][0], serde_json::json!({"path": src, "status": "themed", "changes": 1, "error": null}));
    assert_eq!(data["summary"], serde_json::json!({"files": 1, "refused": 0, "dry_run": true}));
    assert_eq!(std::fs::read_to_string(&src).expect("unchanged"), two_colour);
    let out = dir.path().join("out.svg").to_string_lossy().into_owned();
    assert_eq!(run(&["theme", &src, &src, "--map", "#111=#eee", "--out", &out]).0, 2);
    assert_eq!(run(&["theme", &src, "--map", "nope"]).0, 2);
    assert_eq!(run(&["theme", &src, "--map", "=#eee"]).0, 2);
    assert_eq!(run(&["theme", &src, "--map", "  =#eee"]).0, 2);
    assert_eq!(run(&["theme", &src, "--map", "#111="]).0, 2);
}

fn records(stdout: &str) -> Vec<(String, String)> {
    stdout
        .lines()
        .map(|line| {
            let record: Value = serde_json::from_str(line).expect("one JSON object per line");
            assert_eq!(record["check"], "svgward-allowlist", "{line}");
            let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
            (text(&record["outcome"]), text(&record["part"]["id"]))
        })
        .collect()
}

#[test]
fn check_prints_one_record_per_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let good = write(dir.path(), "good.svg", &corpus("benign"));
    let bad = write(dir.path(), "bad.svg", &corpus("attack:script"));
    let missing = dir.path().join("missing.svg").to_string_lossy().into_owned();
    let format = ["check", "--format", "check-result"];

    let (code, stdout, _) = run(&[&format[..], &[&good, &bad]].concat());
    assert_eq!(code, 1, "{stdout}");
    assert_eq!(records(&stdout), [("pass".to_owned(), good.clone()), ("fail".to_owned(), bad)]);

    let (code, stdout, _) = run(&[&format[..], &[&missing]].concat());
    assert_eq!(code, 2, "{stdout}");
    assert_eq!(records(&stdout), [("error".to_owned(), missing)]);

    assert_eq!(run(&[&format[..], &["--json", &good]].concat()).0, 2);
}

#[test]
fn a_svgo_command_with_an_open_quote_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let text = corpus("attack:onload");
    let src = write(dir.path(), "in.svg", &text);
    let (code, stdout, _) = run(&["fix", &src, "--optimize", "--svgo", "\"unterminated"]);
    assert_eq!(code, 1, "{stdout}");
    assert!(stdout.contains("refused: svgo failed: cannot split"), "{stdout}");
    assert_eq!(std::fs::read_to_string(&src).expect("src"), text);
}

#[test]
fn an_empty_svgo_command_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let text = corpus("attack:onload");
    let src = write(dir.path(), "in.svg", &text);
    let (code, stdout, _) = run(&["fix", &src, "--optimize", "--svgo", "   "]);
    assert_eq!(code, 1, "{stdout}");
    assert!(stdout.contains("refused: svgo failed: empty command"), "{stdout}");
    assert_eq!(std::fs::read_to_string(&src).expect("src"), text);
}

#[test]
fn a_svgo_that_leaves_no_valid_copy_is_refused() {
    // exits 0, but the copy is then not XML, or gone
    for script in ["for a; do out=$a; done\nprintf 'not xml' > \"$out\"\n", "for a; do out=$a; done\nrm \"$out\"\n"] {
        let dir = tempfile::tempdir().expect("tempdir");
        let text = corpus("attack:onload");
        let src = write(dir.path(), "in.svg", &text);
        let fake = write(dir.path(), "fake_svgo.sh", script);
        let (code, stdout, _) = run(&["fix", &src, "--optimize", "--svgo", &format!("sh {fake}")]);
        assert_eq!(code, 1, "{script}: {stdout}");
        assert!(stdout.contains("refused:"), "{script}: {stdout}");
        assert_eq!(std::fs::read_to_string(&src).expect("src"), text);
        assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 2, "the copy is left");
    }
}

#[test]
fn a_config_that_cannot_be_read_is_not_the_default() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "good.svg", &corpus("benign"));
    std::fs::create_dir(dir.path().join("svgward.toml")).expect("mkdir");
    let out = Command::new(env!("CARGO_BIN_EXE_svgward"))
        .args(["check", "--format", "check-result", "good.svg"])
        .current_dir(dir.path())
        .output()
        .expect("run svgward");
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(records(&String::from_utf8_lossy(&out.stdout)), [("error".to_owned(), String::new())]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("svgward.toml"));
}

#[test]
fn a_bad_config_gives_an_error_record() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "good.svg", &corpus("benign"));
    write(dir.path(), "svgward.toml", "[[rules]]\nprofile = 1\n");
    let out = Command::new(env!("CARGO_BIN_EXE_svgward"))
        .args(["check", "--format", "check-result", "good.svg"])
        .current_dir(dir.path())
        .output()
        .expect("run svgward");
    assert_eq!(out.status.code(), Some(2));
    // About the whole run, so the record names no file.
    assert_eq!(records(&String::from_utf8_lossy(&out.stdout)), [("error".to_owned(), String::new())]);
}
