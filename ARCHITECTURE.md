# Architecture

Reviewed against the code on 2026-12-01.

`svgward` is one Python module, `src/svgward/cli.py`, with a Typer command line (`svgward`) on top. A Rust port with
the same command line lives next to it in `crates/svgward/` and replaces the Python code once it is switched over
(`B-261129-rust-port`, [D-261201-rust-port-own-filter](docs/decisions/D-261201-rust-port-own-filter.md)).

## Context

```text
user / CI / AI agent --(svgward check|fix FILE...)--> svgward --(optional --optimize)--> svgo (external command)
                                                        |
                                                        +--> findings on stdout, exit 0/1; fixed SVG on disk
```

No network, no service, no state: files in, findings and rewritten files out.

## Flow

```text
file text -> _parse (defusedxml; refuses DOCTYPE entities, bad XML)
          -> size and <use> expansion limits (refused, exit 1)
          -> _walk: every element, attribute and namespace against the allowlist
                    href / url() / CSS checked by href_problem and css_problem
          -> Result (findings)
check: print one line per finding, exit 1 on any
fix:   sanitize() drops every finding, serialises, re-inspects; --optimize runs svgo then checks again
```

## Parts

- `inspect(text) -> Result`: the read-only check; `sanitize(text) -> (text, findings)`: the rewrite.
- `RefusedError`: input that is never fixed (entities, expansion bomb, oversize, unparsable); `fix` leaves the file
  untouched.
- Allowlist tables at the top of `cli.py`: elements, attributes, URL schemes. A name not listed is a finding.

## Decisions

- Allowlist, never denylist ([docs/policy.md](docs/policy.md)).
- Parsing only through `defusedxml`; `xml.etree` is used for serialisation.
- The tool does not set serving headers (CSP, `nosniff`); that is the server's half of the rule.
- Behaviour is pinned by the attack corpus `tests/corpus.py` run by `tests/test_svgward.py`; a new rule needs a corpus
  entry first.

- No network: an import-linter contract (`pyproject.toml`, run by `just q-lint`) forbids network modules
  ([D-261126-allowlist-offline](docs/decisions/D-261126-allowlist-offline.md)).
- `--json` and `agent-help` are the machine contract (`SCHEMA_VERSION` in `cli.py`).

## Rust port

- `crates/svgward/src/rules.rs`: the allowlist tables and the href, CSS and size rules; `tree.rs`: parsing with
  `roxmltree` into an owned tree and writing it back byte for byte as ElementTree did; `lib.rs`: `inspect` and
  `sanitize`; `main.rs`: the clap command line, text and `--json` output; `pyrepr.rs`: Python's `repr()` for finding
  texts.
- Parity: `tests/golden.py` writes `tests/golden.json` from the Python code (kept current by
  `test_golden_is_current`); `crates/svgward/tests/golden.rs` requires the same findings, statuses and output from
  the Rust code. Deliberate differences are listed in the decision record.
- Gate: `just q-rust` (fmt, clippy, tests) and `just q-deny` (cargo-deny) are part of `just q-check`.

See also [docs/user-stories.md](docs/user-stories.md).
