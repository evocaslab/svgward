---
id: B-261129-rust-port
status: todo
requested: 2026-11-29
area: code
size: l
priority: 20
request: R-2611290000-f4b7
outcome: svgward ships as a Rust binary with the same `check` and `fix` results as the Python version on the whole corpus, and only then is published to a registry; baseline 2026-11-29: Python, `src/svgward/cli.py` (454 lines), tests in `tests/test_svgward.py` plus the corpus, no registry release
---

# Port svgward to Rust, then publish

Maintainer decision (R-2611290000-f4b7): port to Rust first, then publish. This replaces the earlier idea of publishing
the Python package first and porting on demand.

## Plan

1. A decision record in `docs/decisions/`: wrap the `svg-hush` crate for the sanitiser or write our own allowlist
   filter, with the reason. Whatever the choice, svgward keeps its own value: the `check` report, the policy file, the
   agent contract (`--json`, `agent-help`, the skill), the pre-commit hook.
2. A Cargo workspace next to the Python code; the existing tests and the corpus (`tests/corpus.py`) become the
   behaviour spec: a golden test runs both implementations on every corpus file and compares the findings and the
   sanitised output.
3. Same CLI (commands, flags, exit codes, JSON shape with `schema_version`); the pre-commit hook and the GitHub Action
   switch to the binary.
4. Remove the Python implementation in the landing where the golden test passes on the whole corpus.
5. Then publish: the release workflow builds binaries from a tag; the publish step (crates.io and the PyPI binary
   wheel by the shared release kit) is added and run only by the maintainer's decision (AGENTS.md: agents never
   publish or reserve names).

## Done when

- The decision record is landed.
- The Rust `svgward check` and `svgward fix` give the same results as the Python version on every corpus file
  (golden test in CI), and the Python code is removed.
- `just q-check` covers the Rust gate (fmt, clippy, test, cargo-deny) and passes in CI.
- A `v*` tag produces a GitHub release with binaries; registry publication follows the maintainer's setup.

## Not in scope

- New checks or policy features during the port.

## Open

- Crate and package names on the registries wait on the family naming rule (`evocaslab-svgward`).
