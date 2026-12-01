---
id: D-261201-rust-port-own-filter
status: accepted
date: 2026-12-01
reopen_when: svg-hush (or another maintained crate) can report findings per element and attribute and refuse input with reasons, or keeping parity with the Python output costs more than it protects
---

# The Rust port is our own allowlist filter on roxmltree, not a wrapper around svg-hush

## Context

The maintainer decided to port svgward to Rust before publishing it (R-2611290000-f4b7, `B-261129-rust-port`). The
port can either wrap the `svg-hush` crate, which sanitises SVG by an allowlist, or reimplement svgward's own rules
([D-261126-allowlist-offline](D-261126-allowlist-offline.md), [docs/policy.md](../policy.md)) on an XML parser.

## Drivers

- svgward's value is the `check` report (one finding per dropped element or attribute, with the reason), the refusals
  (entities, `<use>` bombs, oversize, unparsable), the policy, and the agent contract (`--json`, `agent-help`).
- The port must give the same results as the Python version on every corpus file, proved by a test, before the
  Python code goes (`tests/golden.json`).
- No network, no state, small dependency tree.

## Considered options

| Option | Fits the drivers | Cost | Hard to undo | Evidence |
| --- | --- | --- | --- | --- |
| **Own allowlist filter on `roxmltree` (read-only parser) with an owned tree and an ElementTree-compatible writer** (chosen) | yes | about 1100 lines of Rust; the parity quirks are ours to keep | no | `crates/svgward/`, the golden test passes on all 60 cases; a CLI cross-check matched stdout, exit codes and written files on 63 files |
| Wrap `svg-hush` and diff its output to derive findings | no: it reports no reasons and does not refuse; its allowlist differs from ours (policy.md comparison), so the corpus results would change | small code, a second allowlist to reconcile | no | docs/policy.md |
| Keep Python, ship a binary with PyInstaller or similar | no: the decision was a port | small | no | R-2611290000-f4b7 |

## Decision

In the context of porting svgward to Rust, facing the need to keep its findings, refusals and output byte for byte,
we chose our own allowlist filter on `roxmltree` over wrapping `svg-hush`, to achieve parity with the Python version
proved by the golden test, accepting that the rules and the serialiser are ours to maintain.

## Consequences

- Good: same findings, statuses, JSON and fixed files as the Python version on the whole corpus; the golden file
  becomes the behaviour spec once the Python code is removed.
- Good: one dependency for XML (`roxmltree`, no unsafe, no DTD expansion); entity declarations are refused before
  parsing, as before.
- Deliberate differences, kept and tested:
  - Nesting deeper than 512 elements is refused (`nesting deeper than 512 elements`); the Python version crashed with
    a `RecursionError` somewhere between 450 and 600 levels.
  - The text after `does not parse:` is roxmltree's message, not expat's (the one case that differed was rewritten
    when the Python code was removed; every other result was the same byte for byte, removal lists included).
  - A size value of `.` counts as 0 px (Python crashed on `float('.')`).
  - A file that cannot be written, or an svgo command that cannot start, is a refusal, not a crash.
- Bad: ElementTree quirks are copied on purpose (comments outside the root dropped, the text after a removed element
  dropped, a `&#13;` in text written back as a raw CR: `B-261201-fix-escape-cr-in-text`).
