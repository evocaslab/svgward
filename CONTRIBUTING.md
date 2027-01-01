# Contributing

svgward is a small hobby project with one maintainer: there is no SLA or support contract, a first answer is meant to
come within a week, and a closed issue is not a verdict on you. Forks are welcome.

## Set up and check

```bash
just q-check   # cargo fmt and clippy, the tests, needs.yaml, zizmor, cargo-deny, reuse lint
```

CI runs the same `just q-check` on every pull request; the `gate` job must be green before a merge.

## A change

1. Open an issue before a large change, so we agree on the direction.
2. A new or changed rule starts with a case in `tests/golden.json` (a `name` and an `input`; `just q-golden` fills
   in the results, and the diff shows what changed). The policy is an allowlist:
   an unlisted element, attribute or namespace is a finding, never a pass.
3. Fixtures are synthetic SVGs you made; never add someone else's file.
4. A change to a `--json` output or `svgward agent-help` gets a `CHANGELOG.md` line (and a `schema_version` bump when
   a key is removed, renamed or retyped).
5. Every commit of an outside contribution carries a `Signed-off-by` line (`git commit --signoff`): with it you
   certify the [Developer Certificate of Origin 1.1](https://developercertificate.org/). There is no contributor
   agreement. Say in the pull request if an
   AI tool wrote part of the change; you must understand and be able to explain all of it.

A vulnerability goes through [SECURITY.md](SECURITY.md), not an issue.
