//! Stamps the git commit into the binary for `svgward --version`: `GIT_SHA` is the short commit of the checkout the
//! crate is built from, or `unknown` (a source archive, no git). It reads the local repository only.

use std::path::Path;
use std::process::Command;

/// The trimmed output of `git <args>` run in the crate's directory, `None` on any failure.
fn git(args: &[&str]) -> Option<String> {
    let dir = std::env::var_os("CARGO_MANIFEST_DIR")?;
    // `core.fsmonitor=false`: the crate folder's own .git/config must not run a command.
    let out = Command::new("git").args(["-c", "core.fsmonitor=false"]).arg("-C").arg(dir).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // A source archive unpacked inside some other repository must not take that repository's commit.
    let tracked = git(&["ls-files", "--error-unmatch", "Cargo.toml"]).is_some();
    let sha = tracked.then(|| git(&["rev-parse", "--short=12", "HEAD"])).flatten();
    println!("cargo::rustc-env=GIT_SHA={}", sha.as_deref().unwrap_or("unknown"));
    if tracked {
        // The HEAD reflog grows on every commit and checkout, also in a linked worktree.
        for name in ["HEAD", "logs/HEAD"] {
            if let Some(path) = git(&["rev-parse", "--path-format=absolute", "--git-path", name])
                && Path::new(&path).exists()
            {
                println!("cargo::rerun-if-changed={path}");
            }
        }
    }
}
