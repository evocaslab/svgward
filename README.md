# svgward

svgward checks or sanitises SVG files by an allowlist, for anyone who serves SVGs that come from users or tools.

<img src="brand/logo-full-en.svg" alt="svgward: the svgward logo" height="64">

- **What.** A command with two actions: `check` reports scripts, event handlers, external fetches, entities and editor
  metadata; `fix` drops everything outside the allowlist and refuses what cannot be made safe.
- **Why.** An SVG can carry code. With an allowlist, an unlisted element, attribute or namespace is a finding, so a new
  trick is caught by default.
- **How.** Install from a clone with `cargo install --locked --path crates/svgward`, then run `svgward check FILE...`
  (nothing is published on a registry yet).

svgward is the SVG checker and sanitiser of EvoCASLab. The package is `evocaslab-svgward`, the command is `svgward`.
The long form `evocaslab-svgward` is the same command and cannot clash with another tool; scripts, hooks and
agent skills call it. For the short form where only the long one is on PATH: `alias svgward=evocaslab-svgward`.

## Features

- Allowlist check: an unlisted element, attribute or namespace is a finding (scripts, event handlers, external
  fetches, entities, editor metadata).
- `fix` removes what is outside the allowlist and refuses a file that cannot be made safe; `--dry-run` shows what
  would go.
- Optional `--optimize` runs svgo and checks the result again.
- `--json` output with a versioned `schema_version`, and `svgward agent-help` for coding agents.
- No network code at all; one static binary for Linux, macOS and Windows.

## Roadmap

Planned, not promised; the maintainer decides order and dates.

- Publishing under the `evocaslab-svgward` package name on the registries (a maintainer decision; nothing is
  published yet).
- More allowlist coverage as new SVG tricks are found; each rule starts as a case in `tests/golden.json`.
- Open tasks live in HQ's backlog, and shipped changes in the [changelog](CHANGELOG.md).

## Use

```bash
svgward check FILE...                      # one line per finding; exit 1 on any finding
svgward check --json FILE...               # one JSON object (schema_version 1)
svgward fix FILE... [--out FILE]           # rewrite in place (or to --out, one file)
svgward fix --dry-run FILE...              # report what fix would remove; write nothing
svgward fix FILE --optimize [--svgo CMD]   # then run svgo and check again
svgward agent-help                         # the contract: commands, exit codes, --json shapes
```

In a clone without installing, `cargo run --quiet --` stands for `svgward`. A `v*` tag builds Linux, macOS and
Windows binaries in the `release` workflow (kept as workflow artifacts).

Exit codes: 0 clean (or every file fixed), 1 a finding or a refused file, 2 usage error.

Policy: [docs/policy.md](docs/policy.md). Serving headers (CSP, `nosniff`) are the other half of the rule and are not
this tool's job. Design: [ARCHITECTURE.md](ARCHITECTURE.md), [user stories](docs/user-stories.md),
[decisions](docs/decisions/), [changelog](CHANGELOG.md).

## Use with AI agents

svgward ships what a coding agent needs: one skill, [skills/svgward/SKILL.md](skills/svgward/SKILL.md) (Agent Skills
format, no scripts), and `svgward agent-help`, a plain-text page with every command, flag, exit code and `--json`
shape. Needs svgward 0.2.0 or newer.

```bash
npx skills add evocaslab/svgward
```

Or point the agent at `skills/svgward/SKILL.md` in a clone. `check` and `fix` take `--json`; every output carries
`schema_version` (now 1), bumped only when a key is removed, renamed or retyped. The agent should not install or
upgrade svgward itself: the user does.

## Develop

```bash
just q-check   # the gate: cargo fmt and clippy, the tests, needs.yaml, zizmor, cargo-deny
just q-golden  # rewrite tests/golden.json's results after a rule change; the diff is the behaviour change
just q-fuzz    # long property run of the sanitiser (10 million cases, about 10 minutes); a failure is saved and replayed
just q-ommascan # security scan (ommascan public profile); results in docs/security.md
just release 0.3.0       # on a clean main: the gate, then tag v0.3.0 (add `push` to push it); publishes nothing
```

A scheduled `nightly` workflow runs the same gate on `main` once a day.

CI runs the same gate on every pull request:
[![ci](https://github.com/evocaslab/svgward/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/evocaslab/svgward/actions/workflows/ci.yml).
How to contribute: [CONTRIBUTING.md](CONTRIBUTING.md); how to report a vulnerability: [SECURITY.md](SECURITY.md).

Agent rules: [AGENTS.md](AGENTS.md). Brand: [BRAND.md](BRAND.md).

## Needs

What this repo needs, by context, is declared in [needs.yaml](needs.yaml) (HQ convention `needs-by-context`).
`uvx --from evocaslab-needs==0.1.2 needs check --context develop` checks a machine; the table below is generated.

<!-- needs:begin -->
| Need | Contexts | Level | Why |
| --- | --- | --- | --- |
| `git` (tool) | develop, ci, release | required | version control and worktrees |
| `cargo` (tool) | develop, test, ci, release | required | builds and tests svgward (`just q-lint`, `just q-test`); rustup installs the pinned toolchain |
| `cargo-deny` (tool) | develop, ci | required | licence, advisory, ban (no network crates) and source check of the dependencies (`just q-deny`) |
| `just` (tool) | develop, ci, release | required | the gate is `just q-check`; a release is `just release` |
| `uv` (tool) | develop, test, ci | required | runs the needs app and zizmor (`just q-needs`, `just q-actions`); the hook test runs prek with uvx |
| `python` (tool) | develop, ci | required | the interpreter uv installs for the gate's helper scripts |
| `svgo` (tool) | run | optional | `svgward fix --optimize` runs it (or the `--svgo` command) |
| `gh` (tool) | develop | optional | issues and pull requests |
| `ommascan` (tool) | develop | optional | public-profile security scan (`just q-ommascan`) |
| `OMMASCAN_RULES` (env) | develop | optional | the ommascan rules directory for `just q-ommascan` |
| `crates.io,static.crates.io,index.crates.io` (network) | develop, ci, release | required | cargo fetches the Rust dependencies |
| `pypi.org,files.pythonhosted.org` (network) | develop, test, ci | required | uv fetches zizmor, prek for the hook test and the helper scripts' dependencies |
<!-- needs:end -->

## License

Code: either of the Apache License 2.0 ([LICENSE-APACHE](LICENSE-APACHE)) or the MIT license
([LICENSE-MIT](LICENSE-MIT)), at your option. Documentation text: CC BY 4.0. The Inter font keeps its OFL-1.1. The
name and logo are not licensed; see [TRADEMARKS.md](TRADEMARKS.md).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
