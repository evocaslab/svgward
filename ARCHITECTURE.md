# Architecture

Reviewed against the code on 2026-11-26.

`svgward` is one Python module, `src/svgward/cli.py`, with a Typer command line (`svgward`) on top.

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

See also [docs/user-stories.md](docs/user-stories.md).
