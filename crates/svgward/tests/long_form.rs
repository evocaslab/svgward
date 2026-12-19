//! The long command form behaves as the short one.

use std::process::Command;

#[test]
fn long_form_answers_as_the_short_one() {
    for args in [["--version"], ["agent-help"]] {
        let run = |bin: &str| Command::new(bin).args(args).output().expect("run").stdout;
        let short = run(env!("CARGO_BIN_EXE_svgward"));
        assert_eq!(run(env!("CARGO_BIN_EXE_evocaslab-svgward")), short, "{args:?}");
    }
}
