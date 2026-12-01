# svgward

svgward checks or sanitises SVG files by an allowlist, for anyone who serves SVGs that come from users or tools.

<img src="brand/logo-full-en.svg" alt="svgward: the svgward logo" height="64">

- **What.** A command with two actions: `check` reports scripts, event handlers, external fetches, entities and editor
  metadata; `fix` drops everything outside the allowlist and refuses what cannot be made safe.
- **Why.** An SVG can carry code. With an allowlist, an unlisted element, attribute or namespace is a finding, so a new
  trick is caught by default.
- **How.** In a clone, run `uv run svgward check FILE...` (nothing is published on a registry yet).

svgward is the SVG checker and sanitiser of EvoCASLab. The package is `evocaslab-svgward`, the command is `svgward`.

## Use

```bash
uv run svgward check FILE...                      # one line per finding; exit 1 on any finding
uv run svgward check --json FILE...               # one JSON object (schema_version 1)
uv run svgward fix FILE... [--out FILE]           # rewrite in place (or to --out, one file)
uv run svgward fix FILE --optimize [--svgo CMD]   # then run svgo and check again
uv run svgward agent-help                         # the contract: commands, exit codes, --json shapes
```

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
just q-check   # the gate: ruff format and lint, the import contract, zizmor, basedpyright, the tests
just q-bulwark # security scan (bulwark public profile); results in docs/security.md
```

CI runs the same gate on every pull request:
[![ci](https://github.com/evocaslab/svgward/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/evocaslab/svgward/actions/workflows/ci.yml).
How to contribute: [CONTRIBUTING.md](CONTRIBUTING.md); how to report a vulnerability: [SECURITY.md](SECURITY.md).

Agent rules: [AGENTS.md](AGENTS.md). Brand: [BRAND.md](BRAND.md).

## Needs

What this repo needs, by context, is declared in [needs.yaml](needs.yaml) (HQ convention `needs-by-context`).
`uv run --script scripts/needs.py check --context develop` checks a machine; the table below is generated.

<!-- needs:begin -->
| Need | Contexts | Level | Why |
| --- | --- | --- | --- |
| `git` (tool) | develop, ci, release | required | version control and worktrees |
| `python` (tool) | run, develop, test, ci, release | required | the interpreter uv installs |
| `uv` (tool) | develop, test, ci, release | required | installs Python and the dependencies, runs the gate, builds, runs scripts/needs.py |
| `just` (tool) | develop, ci | required | the gate is `just q-check` |
| `cargo` (tool) | develop, test, ci, release | required | builds and tests the Rust port (`just q-rust`); rustup installs the pinned toolchain |
| `cargo-deny` (tool) | develop, ci | required | licence, advisory and source check of the Rust dependencies (`just q-deny`) |
| `gh` (tool) | develop | optional | issues and pull requests |
| `bulwark` (tool) | develop | optional | public-profile security scan (`just q-bulwark`) |
| `BULWARK_RULES` (env) | develop | optional | the bulwark rules directory for `just q-bulwark` |
| `pypi.org,files.pythonhosted.org` (network) | develop, ci, release | required | uv sync and uv build fetch the dependencies |
| `crates.io,static.crates.io,index.crates.io` (network) | develop, ci, release | required | cargo fetches the Rust dependencies |
<!-- needs:end -->

## License

Code: either of the Apache License 2.0 ([LICENSE-APACHE](LICENSE-APACHE)) or the MIT license
([LICENSE-MIT](LICENSE-MIT)), at your option. Documentation text: CC BY 4.0. The Inter font keeps its OFL-1.1. The
name and logo are not licensed; see [TRADEMARKS.md](TRADEMARKS.md).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
