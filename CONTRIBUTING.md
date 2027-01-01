# Contributing

svgward is a small hobby project with one maintainer: there is no SLA or support contract, a first answer is meant to
come within a week, and a closed issue is not a verdict on you. Forks are welcome.

## Set up and check

What to install: [docs/needs.md](docs/needs.md).

```bash
just q-check   # the gate: cargo fmt and clippy, the tests, needs.yaml, zizmor, cargo-deny, reuse lint
just q-golden  # rewrite tests/golden.json's results after a rule change; the diff is the behaviour change
just q-fuzz    # long property run of the sanitiser (10 million cases, about 10 minutes); a failure is saved and replayed
just q-ommascan # security scan (ommascan public profile); results in docs/security.md
just release 0.3.0       # on a clean main: the gate, then tag v0.3.0 (add `push` to push it); publishes nothing
```

CI runs the same gate on every pull request ([ci](https://github.com/evocaslab/svgward/actions/workflows/ci.yml)); the
`gate` job must be green before a merge. A scheduled `nightly` workflow runs it on `main` once a day.

## Roadmap

Planned, not promised; the maintainer decides order and dates.

- Publishing under the `evocaslab-svgward` package name on the registries (a maintainer decision; nothing is
  published yet).
- More allowlist coverage as new SVG tricks are found; each rule starts as a case in `tests/golden.json`.

Shipped changes are in the [changelog](CHANGELOG.md).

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
