# Architecture

Reviewed against the code on 2026-12-01.

`svgward` is one Rust crate, `crates/svgward/`, with a clap command line (`svgward`) on top of a small library
(`inspect`, `sanitize`). It replaced the first Python version, with the same results proved on the whole corpus
(`B-261129-rust-port`, [D-261201-rust-port-own-filter](docs/decisions/D-261201-rust-port-own-filter.md)).

## Context

```text
user / CI / AI agent --(svgward check|fix FILE...)--> svgward --(optional --optimize)--> svgo (external command)
                                                        |
                                                        +--> findings on stdout, exit 0/1/2; fixed SVG on disk
```

No network, no service, no state: files in, findings and rewritten files out.

## Flow

```text
file text -> entity pre-check (refuses <!ENTITY: XXE, billion laughs)
          -> parse (roxmltree, read-only) into an owned tree; nesting over DEPTH_LIMIT or bad XML refused
          -> size and <use> expansion limits (SIZE_LIMIT, USE_LIMIT: refused, exit 1)
          -> walk: every element, attribute and namespace against the allowlist
                   href / url() / CSS checked by the rules in rules.rs
          -> findings
check: print one line per finding, exit 1 on any; an input that cannot be read exits 2 (check, fix, theme)
fix:   sanitize() drops every finding, serialises, re-inspects; --optimize runs svgo then checks again
```

## Parts

- `lib.rs`: `inspect(text) -> Result<Vec<String>, Refused>`, the read-only check; `sanitize(text) -> (text,
  removed)`, the rewrite; `Refused`: input that is never fixed (entities, expansion bomb, oversize, too deep,
  unparsable); `fix` leaves the file untouched.
- `rules.rs`: the allowlist tables (elements, attributes, URL schemes) and the href, CSS and size rules. A name not
  listed is a finding.
- `css.rs`: CSS read as tokens (comments, strings, escapes, `url()` and functions), for the CSS rules.
- `tree.rs`: parsing with `roxmltree` into an owned tree and writing it back in the first version's (ElementTree)
  form, so fixed files did not change in the switch.
- `main.rs`: the command line, text and `--json` output (`SCHEMA_VERSION`), `agent-help`; `pyrepr.rs`: the quoting
  of names in finding texts (Python `repr()` style, kept for the same output).

## Decisions

- Allowlist, never denylist ([docs/policy.md](docs/policy.md)).
- The tool does not set serving headers (CSP, `nosniff`); that is the server's half of the rule.
- Behaviour is pinned by `tests/golden.json`: every case's input with its exact findings, statuses, removals and
  output, checked by `crates/svgward/tests/golden.rs` (plus the attack-marker and benign-feature checks there). A
  new rule needs a case first; `just q-golden` rewrites the results and the diff shows the behaviour change.
- No network ([D-261126-allowlist-offline](docs/decisions/D-261126-allowlist-offline.md)): `clippy.toml` forbids
  the `std::net` types and `deny.toml` bans the HTTP, TLS, socket and async-runtime crates; both run in the gate.
- `--json` and `agent-help` are the machine contract (`SCHEMA_VERSION` in `main.rs`).
- Release: a `v*` tag builds Linux, macOS and Windows binaries as workflow artifacts; a GitHub release and registry
  publishing are the maintainer's steps.

See also [docs/user-stories.md](docs/user-stories.md).
