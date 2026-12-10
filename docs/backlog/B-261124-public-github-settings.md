---
id: B-261124-public-github-settings
status: blocked
requested: 2026-11-24
area: docs
size: s
priority: 12
request: R-2611240152-8d82
blocked_by: evocaslab/svg-safe-history#1
due: 2026-12-03
---

# Public-ready: GitHub security settings not visible (unknown)

Filed from the public-candidates round (request R-2611240152-8d82); the line comes from
`just repos-public-ready svgward` (run in evocaslab/hq).

The `github-settings` check reports `unknown`: no admin token, or a private repo on a free plan. Read-only evidence of secret scanning, push protection, Dependabot and branch protection is needed. This is a step the maintainer can run (admin token) or confirm after the repo is created on a plan that exposes the settings; file it as a `manual-action` issue (`just docs-actions-add`). Reasoning: [supply-chain-security](https://github.com/evocaslab/hq/blob/main/practices/supply-chain-security.md#before-a-repo-goes-public).

## Done when

- A `manual-action` issue exists for the maintainer with the exact commands.
- `just repos-public-ready svgward` (run in evocaslab/hq) prints `ok      github-settings`.

## Progress

- 2026-11-26: manual action svg-safe#1 filed with the exact `gh api` commands. GitHub hides these settings on a private
  free-plan repo, so they can only be set and read once the repo is public. Left: the maintainer runs it, the check
  prints `ok      github-settings`, then this file is deleted (R-2611260357-36e4).
- 2026-11-26 (R-2611262139-e385): the repo is now `evocaslab/svgward`, a fresh single-commit history; the old repo and
  its issues (#1 included) are `evocaslab/svg-safe-history` (private). The commands of #1 apply to `evocaslab/svgward`.
