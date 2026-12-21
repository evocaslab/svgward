# svgward: rules for agents

Read [README.md](README.md) first. `svgward` (named by the maintainer 2026-11-23, hq#175; package `evocaslab-svgward`,
command `svgward`): do not publish to any registry, do not change the repo's visibility, and do not reserve the
registry names yourself; those are the maintainer's decisions.

- Edit files with Edit/Write, not `cat >`, `sed -i` or Python heredocs through Bash.
- The behaviour spec is `tests/golden.json` (input, findings, statuses, removals, output per case; `attack:` names
  carry a marker that must not survive `fix`), checked by `crates/svgward/tests/golden.rs`. A new rule needs a case
  first: add its `name` and `input`, run `just q-golden`, and read the diff (a changed line is a behaviour change).
  Allowlist, never denylist: an unlisted element, attribute or namespace is a finding.
- Fixtures are synthetic; never add a real client's or private repo's SVG.
- Gate: `just q-check` (cargo fmt, clippy with `-D warnings`, the tests, needs.yaml, zizmor, cargo-deny, `reuse lint`). The `gate`
  CI job runs the same recipe on every pull request and is the required check on `main`; land through a pull
  request once it is green.
- No network: never use `std::net` (clippy.toml) or add an HTTP, TLS, socket or async-runtime crate (deny.toml).
- Cite the request id (`R-...`) in commits. Work on a branch.
- Licence (decided, HQ option B): code `MIT OR Apache-2.0`, docs CC BY 4.0, the name and logo reserved
  (`TRADEMARKS.md`). New code and docs take these licences; do not change them.
- The `--json` outputs and `svgward agent-help` are a contract: a removed, renamed or retyped key bumps
  `SCHEMA_VERSION` and gets a CHANGELOG line; keep `skills/svgward/SKILL.md` in step.
- CI workflows in `.github/workflows/` run the gate only; the release workflow runs on a `v*` tag or by hand, builds only (binaries as workflow artifacts), and has no publish step.

- Conformance: dev-flow
- Development flow: this repo follows [HQ dev-flow](https://github.com/evocaslab/hq/blob/main/practices/dev-flow.md)
  (kind: CLI tool; tiers T0 to T4, landing through the pull request gate, release build on a `v*` tag); its path is the
  Atlas model `docs/architecture/dev-flow/`.
- T0 commit: the `prek` commit hooks. T1 push: `just q-check`, advisory. T2 landing: a pull request with the required
  check `gate`. T3 after merge: `ci.yml` on `main`. T4 nightly: `nightly.yml` (`just q-check` on `main`). A red T3 or
  T4 blocks a deploy and a release tag, never a landing.
- Release: `just release <X.Y.Z> [push]` from a green `main` runs the gate, then tags; never tag by hand. It publishes
  nothing.
- A refusal at commit or landing is fixed at its cause on the branch, then run again. Never `--no-verify` or `SKIP=`,
  never a hand-written push to main; a weakened gate needs a `Gate-change:` line.
- WIP is committed and pushed to the work branch too. An unlanded or WIP branch merges `origin/main` first, then
  continues, and lands only by the dev flow.

## Recipes

| Prefix | Meaning |
| --- | --- |
| `q-` | quality: `q-fmt`, `q-lint` (fmt check, clippy), `q-test`, `q-golden` (rewrite tests/golden.json), `q-fuzz` (long property run), `q-needs` (needs.yaml), `q-actions` (zizmor), `q-deny` (cargo-deny), `q-reuse` (`reuse lint`, REUSE.toml), `q-check` (the gate) |
| `release` | `release <X.Y.Z> [push]`: the gate, then the annotated tag (`scripts/release.sh`) |

The root `justfile` imports `just/*.just`.

## Tasks live in HQ

This repo keeps no `docs/backlog/B-*.md` files: its tasks live in HQ's backlog (`backlog_repo.source = hub`,
exported at `975d8552a072596ece3aa9112c21a35776338c2a`). Pick, claim, note, file and close them with the `hq` MCP (`backlog_next`,
`backlog_file`, `backlog_done`) or `hq backlog`; the `no-backlog-files` hook refuses an item file. The old
text of an item: `git show 975d8552a072596ece3aa9112c21a35776338c2a:docs/backlog/<id>.md`. Practice:
[tasks-in-hq](https://github.com/evocaslab/hq/blob/main/practices/tasks-in-hq.md).
