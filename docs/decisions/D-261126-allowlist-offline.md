---
id: D-261126-allowlist-offline
status: accepted
date: 2026-11-26
reopen_when: a real SVG use needs an element or attribute the allowlist cannot express, or a check needs a fetch
---

# Allowlist, refuse what cannot be fixed, never touch the network

## Context

svgward checks SVG files that come from users, editors and AI agents before they are stored or served. An SVG is XML
that can carry scripts, event handlers, external fetches, entities and CSS imports; new tricks appear every year
(policy and the measured comparison with DOMPurify, svgo, svg-hush and usvg: [docs/policy.md](../policy.md)).

## Drivers

- A trick nobody listed must not pass.
- A file that cannot be made safe by dropping parts must stay untouched and be reported.
- Same input, same result; no network, no state.

## Considered options

| Option | Fits the drivers | Cost | Hard to undo | Evidence |
| --- | --- | --- | --- | --- |
| **Allowlist of elements, attributes, namespaces and URL schemes; refuse entities, expansion bombs, oversize and unparsable input; no network module imported** (chosen) | yes | a rare legitimate feature needs a list entry | no | `crates/svgward/src/rules.rs`, `tests/golden.json`, the network bans in `clippy.toml` and `deny.toml` (the Python version had `src/svgward/cli.py` and an import-linter contract) |
| Denylist of known bad names | no: misses new tricks | none | no | docs/policy.md |
| Fix everything, never refuse | no: an entity or bomb cannot be fixed safely | none | no | `crates/svgward/tests/golden.rs::dos_samples_are_refused` |

## Decision

In the context of SVG input from untrusted sources, facing unknown future tricks, we chose an allowlist with refusal of
unfixable input and no network access over a denylist, to achieve that anything unlisted is a finding, accepting that
a legitimate but unlisted feature is dropped until it is added with a corpus entry.

## Consequences

- Good: a new attack is a finding by default; the import contract (`just q-lint`) keeps the tool offline.
- Bad: some editor features are dropped; serving headers (CSP, `nosniff`) stay the server's job.
