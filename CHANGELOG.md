# Changelog

All notable changes to svgward. The format follows Keep a Changelog; versions follow semantic versioning. The
`--json` outputs carry `schema_version`, bumped only when a key is removed, renamed or retyped.

## Unreleased (0.4.0)

### Fixed

- `<polyline>` and `<polygon>` count vertices from `points` and `<path>` counts from `d`.
- Animations read `from`, `to` and `by` as single values instead of splitting them at `;` (only `values` is split).
- `fix --optimize` defaults `--svgo` to plain `svgo` instead of naming a missing `svgo.config.mjs`.
- On Windows, `svgward.toml` path globs match paths with a leading `.\` as well as backslashes.
- The motion rules overlay `animation-duration` and `animation-iteration-count` longhands on `animation` shorthand
  items in the same rule, and count `transition-property` and `transition-duration` as motion.
- The motion rules count `<set>` as a SMIL animation.
- On Windows, `svgward.toml` path globs match paths written with backslashes.
- The size limit counts a negative `var()` value as negative, so subtracting it no longer hides a large canvas.
- The size limit refuses a value that takes away what cannot be read; it counted as 0.
- The size limit refuses a `var()` that a size uses when its custom property or fallback cannot be read or is more
  than one part, and a size that divides by, or takes `min()`, `max()` or `clamp()` of, what cannot be told.
- `context-fill` and `context-stroke` in upper case count as taking the paint of the shape.
- `theme` puts the dark-mode `<style>` after the file's own, so its rules win over rules of the same specificity.
- The size limit refuses a `var()` with several values where it is taken away, divides or meets a negative number; the
  largest value was used there, so a large canvas could pass.
- The size limit refuses an animation that adds to the root size (`by`, `additive="sum"`, `accumulate="sum"`, or a CSS
  `animation-composition` other than `replace`); the sum was not counted.
- The size limit refuses an overshooting CSS easing (`cubic-bezier()` or `linear()`) where the root size can change;
  it was not read.

### Added

- `check --profile logo|icon|illustration|diagram|upload|animated` (and `--served-as-image`) adds the rules of the
  SVG's class; `svgward.toml` picks profiles by path glob (docs/profiles.md). Without either, `check` is unchanged.
- `check --format check-result` prints one `check-result/1` record per file (JSON lines); a file that cannot be
  read is an `error` record.

### Changed

- `check`, `fix` and `theme` exit 2 ("could not check"), not 1, when an input cannot be read (missing, a folder, no
  permission). With several files, 2 wins over 1. Text and `--json` output are unchanged.
- A file of over 10,000 plain elements is refused as "holds over 10000 elements", no longer in the words of `<use>`.
- The `release` workflow cross-builds the macOS (arm64) binary on Linux with cargo-zigbuild; no macOS runner is needed.

### Fixed

- `fix` and `theme` could leave a file half written when the write was stopped or failed (a full disk). They now write
  beside the old file and rename into place.
- A linked SVG stays a link. A failed `fix --optimize` leaves the file as it was: svgo works on a copy.
- A folder that is not writable is named in the error, with what to do.
- `fix` with several files and `--out` now exits 2 (a usage error, as in `theme --out`), not 1.

### Security

Check and fix files again that a page inlines: `check` reports more than before.

- `check` reports what an XML parser and the HTML parser of a page read differently: a comment that starts with `>` or
  `->`, `</` inside a style sheet, an element inside `<title>` or `<desc>`, a namespace prefix on an SVG element, an
  XLink prefix other than `xlink`, attribute names that differ only in case, a malformed XML declaration, and the
  character references `&#x80;` to `&#x9F;`. `fix` removes them or writes them in a form both read alike.
- Attributes are checked as both parsers read them: a raw line break or tab in a CSS string, an escape, an `id` or a
  `#` link is a finding, and a load that only HTML would see is one too.
- `fix` checks its own result, and refuses the file when that would not pass `check`.
- A comment that holds `<?` or a doctype is a finding and `fix` drops it.
- The `<use>` limit follows the first element with an id and percent-encoded fragments. Nested patterns, masks, clip
  paths and markers have a limit of their own (1,000,000 drawn elements, estimated), which counts references in
  attributes, animations, custom properties and sheets, inherited values, and markers once per vertex. A very long
  chain of references is refused instead of overflowing the stack.
- Class names, ids and selectors are compared as a browser compares them; a selector that cannot be read counts for
  every element.
- The size limit of the root reads CSS units, exponents, `calc()` and `var()`, in its attributes, its `style`, sheets
  and animations; before, only plain numbers and `px` in attributes. `docs/policy.md` lists what it does not read.
- Less time for unusual files: instructions in text and nested brackets no longer take the square of the size,
  references and size values have a budget each and a file over it is refused, as are over 1000 attributes on one
  element.

## [0.3.0] - 2026-12-23

### Added

- `.pre-commit-hooks.yaml` ships the `svgward` hook (prek), built from the `rev` a repo names.

### Changed

- The Cargo package is `evocaslab-svgward` (command and library stay `svgward`); the command also ships as
  `evocaslab-svgward`, and `--version` names the package.

### Security

- A file whose XML declaration names an encoding other than UTF-8 (or US-ASCII with only ASCII bytes) is now
  refused: the checks read UTF-8, and a browser decodes by the declaration.

## 0.2.1 - 2026-12-14

### Security

- Version 0.2.0 and earlier let some CSS and processing instructions that load an external resource pass `check`, and
  `fix` kept the CSS. Upgrade; details are in the repository's security advisories.

### Added

- `svgward --version` names the commit it was built from, as `svgward 0.2.0 (<sha>)`, or `(unknown)` outside a git
  checkout. The `--json` outputs and `agent-help` are unchanged.
- `svgward fix --dry-run`: reports what `fix` would remove or refuse and writes nothing (not with `--optimize`). The
  `fix --json` summary gains `"dry_run": bool` (a new key, `schema_version` stays 1); `agent-help` and the skill
  name the flag.
- `skills/svgward/references/agent-help.txt`: the `agent-help` page shipped with the skill, generated by `just
  q-golden` and checked by a test.
- A property test of the sanitiser invariant (`crates/svgward/tests/props.rs`, proptest): generated SVG trees
  with scripts, handlers, external references, CSS imports and nested `foreignObject`; `fix` output must check clean,
  keep none of them and be a fixed point. 256 cases in the gate, `just q-fuzz [cases]` for a long run.

### Changed

- `fix` writes a carriage return in text as `&#13;` (attributes already did), so a second `fix` no longer turns it
  into a line feed.
- svgward is now a Rust binary (`crates/svgward/`, install with `cargo install --locked --path crates/svgward`) with
  the same `check`, `fix` and `agent-help` command line, text output, `--json` shapes (`schema_version` 1, unchanged)
  and exit codes. The Python package is removed. Decision record `D-261201-rust-port-own-filter`.
- `tests/golden.json` is the behaviour spec: every corpus case with its exact results, first written from the Python
  version (all 60 cases matched; only one parser message text differs). `just q-golden` rewrites it after a rule
  change.
- The gate (`just q-check`, CI job `gate`) is cargo fmt, clippy, the tests, needs.yaml, zizmor and cargo-deny; the
  no-network rule is enforced by clippy (`std::net`) and cargo-deny (network crates) instead of import-linter.
- The `release` workflow builds Linux, macOS and Windows binaries as workflow artifacts (no publish step).
- A parse error's text after `does not parse:` is the new parser's message.

### Fixed

- Stricter checks of style sheets, CSS values and processing instructions.
- Nesting deeper than 512 elements is refused instead of crashing; a size of `.` counts as 0 px instead of
  crashing; a file that cannot be written, or an svgo command that cannot start, is a refusal instead of a crash.

## 0.2.0 - 2026-11-26

### Added

- `--json` on `check` and `fix`: one object with `schema_version` 1, `command`, `files` and `summary`.
- `svgward agent-help`: the plain-text contract for AI agents (commands, exit codes, the `--json` shapes).
- `skills/svgward/SKILL.md` (Agent Skills format) and the README "Use with AI agents" section.
- An import contract (import-linter) in the gate: the package imports no network module.

### Changed

- The package is `evocaslab-svgward`; the command stays `svgward`.
- Licence: `MIT OR Apache-2.0` for the code, CC BY 4.0 for the docs; the name and logo are reserved (`TRADEMARKS.md`).

## 0.1.0 - 2026-11-24

### Added

- `svgward check` and `svgward fix` (with `--out`, `--optimize`, `--svgo`): allowlist check and sanitiser for SVG.
