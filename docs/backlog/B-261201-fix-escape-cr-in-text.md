---
id: B-261201-fix-escape-cr-in-text
status: todo
requested: 2026-12-01
area: code
size: s
priority: 0
request: R-2612011438-2ca5
outcome: `svgward fix` is idempotent on text that holds a `&#13;`; baseline 2026-12-01: the fixed file has a raw CR, so reading it again turns it into a LF (corpus entry `parity:escapes`)
---

# Keep a `&#13;` in text as `&#13;` when fixing

ElementTree writes the text escapes `& < >` only, so a character reference `&#13;` in text comes out as a raw CR.
Reading the fixed file normalises that CR to a LF, so a second `fix` changes the file again. Both implementations do
this today (the Rust port copies ElementTree on purpose, `D-261201-rust-port-own-filter`); the golden test excuses
this one case.

## Done when

- `fix` writes a CR in text as `&#13;` (attributes already do), in the implementation that is current then.
- `tests/golden.json` is regenerated and the idempotence exception in `crates/svgward/tests/golden.rs` is removed.
- A CHANGELOG line names the changed output.
