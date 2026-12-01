# Quality: format, lint, types, tests. `q-check` is the gate.

# Format the code.
[group('quality')]
q-fmt:
    uv run ruff format .

# Check format, lint rules and the import contract (no network modules).
[group('quality')]
q-lint:
    uv run ruff format --check .
    uv run ruff check .
    uv run lint-imports

# Type-check with basedpyright.
[group('quality')]
q-types:
    uv run basedpyright

# Run the tests (the attack corpus and the benign logo).
[group('quality')]
q-test:
    uv run pytest -q

# Bulwark public-profile scan; needs `bulwark` on PATH and BULWARK_RULES (findings: fix or record in docs/security.md)
[group('quality')]
q-bulwark:
    bulwark scan static . --rules "${BULWARK_RULES:?set BULWARK_RULES to the bulwark rules directory}" --preset public --format result

# needs.yaml is valid and the README needs table is current (scripts/needs.py, vendored from HQ).
[group('quality')]
q-needs:
    uv run --script scripts/needs.py lint
    uv run --script scripts/needs.py render --check

# Audit the GitHub workflows and dependabot.yml with zizmor (pinned; offline audits unless GH_TOKEN is set).
[group('quality')]
q-actions:
    uvx zizmor@1.32.0 .github

# Rust port: format, clippy (warnings are errors), tests including the parity test against tests/golden.json.
[group('quality')]
q-rust:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked

# Licences, advisories, bans and sources of the Rust dependencies (cargo-deny, deny.toml).
[group('quality')]
q-deny:
    cargo deny --locked check

# The gate: lint, needs, actions, types, tests, the Rust port and its dependencies.
[group('quality')]
q-check: q-lint q-needs q-actions q-types q-test q-rust q-deny
