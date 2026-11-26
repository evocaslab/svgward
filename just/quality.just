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

# The gate: lint, types, tests.
[group('quality')]
q-check: q-lint q-types q-test
