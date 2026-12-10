---
id: B-261201-release-binaries-github-release
status: blocked
requested: 2026-12-01
area: ci
size: s
priority: 5
request: R-2611290000-f4b7
outcome: a `v*` tag gives a GitHub release with the svgward binaries attached; baseline 2026-12-01: the `release` workflow builds Linux, macOS and Windows archives as workflow artifacts only (AGENTS.md: builds only)
blocked_by: svgward#9
due: 2026-12-08
---

# A `v*` tag gives a GitHub release with the binaries

The last "Done when" line of the finished Rust port (`B-261129-rust-port`). AGENTS.md says the release workflow builds
only, so whether CI may create a release, as a draft or published, is the maintainer's call. The maintainer question
asks it; the recommendation is a draft release that the maintainer publishes.

## Done when

- On the maintainer's answer: the `release` workflow creates the release the answer names (`contents: write` on the
  tag build only), the AGENTS.md release line says so, and a test tag's run shows the archives attached; or the item
  is closed with "build only stays".

## Not in scope

- Registry publishing (crates.io, PyPI): the maintainer's step, HQ's `B-261123-public-registries`.
