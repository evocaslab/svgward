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
    cargo test --workspace --locked --no-fail-fast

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

# Ommascan public-profile scan; needs `ommascan` on PATH and OMMASCAN_RULES (findings: fix or record in docs/security.md)
[group('quality')]
q-ommascan:
    ommascan scan static . --rules "${OMMASCAN_RULES:?set OMMASCAN_RULES to the ommascan rules directory}" --preset public --format result

# needs.yaml is valid and the table in docs/needs.md is current (evocaslab-needs==0.2.0).
[group('quality')]
q-needs:
    uvx --from evocaslab-needs==0.2.0 needs lint
    uvx --from evocaslab-needs==0.2.0 needs render --check

# Audit the GitHub workflows and dependabot.yml with zizmor (pinned; offline audits unless GH_TOKEN is set).
[group('quality')]
q-actions:
    uvx zizmor@1.32.0 .github

# Licences, advisories, bans (network crates among them) and sources of the dependencies (cargo-deny, deny.toml).
[group('quality')]
q-deny:
    cargo deny --locked check

# Every file has a licence and a copyright holder (REUSE.toml, reuse-tool pinned).
[group('quality')]
q-reuse:
    uvx reuse@6.2.0 lint

# The gate: format, clippy, tests, needs, actions, the dependencies and the REUSE licence check.
[group('quality')]
q-check: q-lint q-test q-needs q-actions q-deny q-reuse
