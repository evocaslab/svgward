# Security scan record

`just q-ommascan` runs `ommascan scan static . --preset public` (rules, gitleaks history, zizmor, osv). It needs `ommascan`
on `PATH` and `OMMASCAN_RULES` set to the ommascan clone's `rules/` directory. It is not part of `q-check`: the scan needs
the ommascan binary, which CI does not have. Findings are fixed or recorded here, one by one (B-261124-public-bulwark-scan,
R-2611240152-8d82, R-2611260357-36e4).

## Last scan: 2026-11-26

ommascan `0.1.0 (v0.1.0-645-g8995895)`.

| Rule | Where | Severity | Decision |
| --- | --- | --- | --- |
| `artipacked` (zizmor) | `.github/workflows/ci.yml` | high | Fixed on `claude/svgward-workflow-pins` (`5bd567a`): `persist-credentials: false`. |
| `artipacked` (zizmor) | `.github/workflows/release.yml` | high | Fixed on the same branch. |

The tree of `claude/svgward-workflow-pins` scans clean (no findings, none suppressed). Once that branch lands, `main`
has no open finding; rerun `just q-ommascan` after it lands and update this page.
