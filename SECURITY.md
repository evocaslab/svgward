# Security policy

## Supported versions

Only the latest release (the newest `v*` tag) gets fixes.

## Reporting a vulnerability

Report it privately through GitHub: **Security** tab, **Report a vulnerability**
(<https://github.com/evocaslab/svgward/security/advisories/new>). Do not open a public issue for it. If you cannot use
GitHub, email **[security@evocaslab.com](mailto:security@evocaslab.com)**.

Include what you found, how to reproduce it (a minimal SVG is ideal) and the version. A first answer comes within a
week.

## What counts

svgward's job is to refuse or strip anything that can run a script, fetch a resource or carry an entity. An SVG that
passes `svgward check`, or comes out of `svgward fix`, and can still do one of those is a vulnerability. What the
allowlist covers is in [docs/policy.md](docs/policy.md); serving headers (CSP, `nosniff`) are out of scope.
