# Quality: format, lint, tests, dependencies. `q-check` is the gate.

# Format the code.
[group('quality')]
q-fmt:
    cargo fmt --all

# Check the format and clippy (warnings are errors; clippy.toml forbids std::net, the no-network rule).
[group('quality')]
q-lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings

# Run the tests: the golden spec (tests/golden.json), the attack and benign checks, the command line.
[group('quality')]
q-test:
    cargo test --workspace --locked

# Rewrite tests/golden.json and the skill's agent-help reference from the code; a changed line is a behaviour change.
[group('quality')]
q-golden:
    SVGWARD_BLESS=1 cargo test --locked --test golden every_case_matches_golden
    SVGWARD_BLESS=1 cargo test --locked --test cli skill_reference_is_the_agent_help_page
    git diff --stat -- tests/golden.json skills/svgward/references

# Long property run of the sanitiser invariant (crates/svgward/tests/props.rs); default about 10 minutes of cases.
[group('quality')]
q-fuzz cases="10000000":
    PROPTEST_CASES="{{cases}}" cargo test --release --locked --test props

# Bulwark public-profile scan; needs `bulwark` on PATH and BULWARK_RULES (findings: fix or record in docs/security.md)
[group('quality')]
q-bulwark:
    bulwark scan static . --rules "${BULWARK_RULES:?set BULWARK_RULES to the bulwark rules directory}" --preset public --format result

# needs.yaml is valid and the README needs table is current (evocaslab-needs==0.1.2).
[group('quality')]
q-needs:
    uvx --from evocaslab-needs==0.1.2 needs lint
    uvx --from evocaslab-needs==0.1.2 needs render --check

# Audit the GitHub workflows and dependabot.yml with zizmor (pinned; offline audits unless GH_TOKEN is set).
[group('quality')]
q-actions:
    uvx zizmor@1.32.0 .github

# Licences, advisories, bans (network crates among them) and sources of the dependencies (cargo-deny, deny.toml).
[group('quality')]
q-deny:
    cargo deny --locked check

# The gate: format, clippy, tests, needs, actions and the dependencies.
[group('quality')]
q-check: q-lint q-test q-needs q-actions q-deny
