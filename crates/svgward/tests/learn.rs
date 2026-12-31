//! The `learn/a-picture-that-runs-code.md` lesson: `bad.svg` has a handler and a script, `good.svg` is clean, `fix`
//! makes a copy of `bad.svg` clean, and every file and command output quoted on the page equals the real one.
#![expect(clippy::expect_used, reason = "a test fails loudly on a missing file or a broken run")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_repo_file(rel: &str) -> String {
    std::fs::read_to_string(repo_root().join(rel)).expect(rel)
}

fn run(args: &[&str]) -> (i32, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_svgward"));
    let out = cmd.current_dir(repo_root()).args(args).output().expect("run svgward");
    (out.status.code().expect("exit code"), String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Fenced code blocks in a markdown file as `(info, body)` pairs, with trailing newlines preserved.
fn code_blocks(markdown: &str) -> Vec<(&str, String)> {
    let mut blocks = Vec::new();
    let mut current: Option<(&str, String)> = None;
    for line in markdown.lines() {
        if let Some(info) = line.strip_prefix("```") {
            match current.take() {
                Some(block) => blocks.push(block),
                None => current = Some((info.trim(), String::new())),
            }
        } else if let Some((_, body)) = &mut current {
            body.push_str(line);
            body.push('\n');
        }
    }
    assert!(current.is_none(), "unclosed code block");
    blocks
}

fn blocks_of<'a>(blocks: &'a [(&str, String)], kind: &str) -> Vec<&'a str> {
    blocks.iter().filter(|(info, _)| *info == kind).map(|(_, body)| body.as_str()).collect()
}

#[test]
fn check_finds_handler_and_script_in_bad_and_nothing_in_good() {
    let (bad_code, bad_out) = run(&["check", "learn/bad.svg"]);
    assert_eq!(bad_code, 1, "{bad_out}");
    assert!(bad_out.contains("handler onload"), "{bad_out}");
    assert!(bad_out.contains("element <script>"), "{bad_out}");

    let findings = svgward::inspect(&read_repo_file("learn/bad.svg")).expect("inspect bad.svg");
    assert_eq!(findings, ["<svg> handler onload", "element <script>"]);

    let (good_code, good_out) = run(&["check", "learn/good.svg"]);
    assert_eq!(good_code, 0, "{good_out}");
    assert!(good_out.contains("0 with findings"), "{good_out}");
    assert_eq!(svgward::inspect(&read_repo_file("learn/good.svg")), Ok(vec![]));
}

#[test]
fn fix_makes_a_copy_of_bad_clean() {
    let dir = tempfile::tempdir().expect("tempdir");
    let copy = dir.path().join("bad.svg");
    std::fs::copy(repo_root().join("learn/bad.svg"), &copy).expect("copy bad.svg");
    let copy_arg = copy.to_string_lossy().into_owned();

    let (fix_code, fix_out) = run(&["fix", &copy_arg]);
    assert_eq!(fix_code, 0, "{fix_out}");
    assert!(fix_out.contains("fixed, removed 2"), "{fix_out}");

    let (check_code, check_out) = run(&["check", &copy_arg]);
    assert_eq!(check_code, 0, "{check_out}");

    let cleaned = std::fs::read_to_string(&copy).expect("read cleaned copy");
    assert_eq!(svgward::inspect(&cleaned), Ok(vec![]));
    assert_eq!(cleaned, read_repo_file("learn/good.svg"));
}

#[test]
fn lesson_page_quotes_equal_files_and_tool_output() {
    let page = read_repo_file("learn/a-picture-that-runs-code.md");
    let blocks = code_blocks(&page);

    let xml_blocks = blocks_of(&blocks, "xml");
    assert_eq!(xml_blocks.len(), 2, "expected bad.svg and good.svg blocks");
    assert_eq!(xml_blocks[0], read_repo_file("learn/bad.svg"));
    assert_eq!(xml_blocks[1], read_repo_file("learn/good.svg"));

    let bash_blocks = blocks_of(&blocks, "bash");
    assert_eq!(bash_blocks.len(), 4, "expected four commands");
    assert_eq!(bash_blocks[0], "svgward check learn/bad.svg\n");
    assert_eq!(bash_blocks[1], "svgward check learn/good.svg\n");
    assert_eq!(bash_blocks[2], "svgward fix learn/bad.svg --out fixed.svg\n");
    assert_eq!(bash_blocks[3], "svgward check fixed.svg\n");

    let text_blocks = blocks_of(&blocks, "text");
    assert_eq!(text_blocks.len(), 4, "expected four quoted command outputs");

    let (code, bad_out) = run(&["check", "learn/bad.svg"]);
    assert_eq!(code, 1);
    assert_eq!(text_blocks[0], bad_out);

    let (code, good_out) = run(&["check", "learn/good.svg"]);
    assert_eq!(code, 0);
    assert_eq!(text_blocks[1], good_out);

    let dir = tempfile::tempdir().expect("tempdir");
    let fixed = dir.path().join("fixed.svg");
    let fixed_arg = fixed.to_string_lossy().into_owned();

    let (code, fix_out) = run(&["fix", "learn/bad.svg", "--out", &fixed_arg]);
    assert_eq!(code, 0);
    assert_eq!(text_blocks[2], fix_out);

    let (code, fixed_check_out) = run(&["check", &fixed_arg]);
    assert_eq!(code, 0);
    assert_eq!(text_blocks[3], fixed_check_out);
    assert_eq!(std::fs::read_to_string(&fixed).expect("read fixed.svg"), read_repo_file("learn/good.svg"));
}
