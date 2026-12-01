# svgward: rules for agents

Read [README.md](README.md) first. `svgward` (named by the maintainer 2026-11-23, hq#175; package `evocaslab-svgward`,
command `svgward`): do not publish to any registry, do not change the repo's visibility, and do not reserve the
registry names yourself; those are the maintainer's decisions.

- Edit files with Edit/Write, not `cat >`, `sed -i` or Python heredocs through Bash.
- The behaviour corpus is `tests/corpus.py` (attacks) with `tests/test_svgward.py`. A new rule needs a corpus entry
  first. Allowlist, never denylist: an unlisted element, attribute or namespace is a finding.
- Fixtures are synthetic; never add a real client's or private repo's SVG.
- Gate: `just q-check` (ruff, import-linter, zizmor, basedpyright, pytest, cargo fmt/clippy/test, cargo-deny).
  While both implementations exist, a rule change goes into both and `tests/golden.json` is regenerated
  (`uv run python tests/golden.py`); the Rust golden test must pass. The `gate` CI job runs the same recipe on
  every pull request and is the required check on `main`; land through a pull request once it is green.
- Cite the request id (`R-...`) in commits. Work on a branch.
- Licence (decided, HQ option B): code `MIT OR Apache-2.0`, docs CC BY 4.0, the name and logo reserved
  (`TRADEMARKS.md`). New code and docs take these licences; do not change them.
- The `--json` outputs and `svgward agent-help` are a contract: a removed, renamed or retyped key bumps
  `SCHEMA_VERSION` and gets a CHANGELOG line; keep `skills/svgward/SKILL.md` in step.
- CI workflows in `.github/workflows/` run the gate only; the release workflow runs on a `v*` tag or by hand, builds only, and has no publish step.

## Recipes

| Prefix | Meaning |
| --- | --- |
| `q-` | quality: `q-fmt`, `q-lint`, `q-types`, `q-test`, `q-needs` (needs.yaml), `q-actions` (zizmor), `q-rust` (cargo fmt, clippy, test), `q-deny` (cargo-deny), `q-check` (the gate) |

The root `justfile` imports `just/*.just`.
