# Usage

## Names

The package is `evocaslab-svgward`, the command is `svgward`.
The long form `evocaslab-svgward` is the same command and cannot clash with another tool; scripts, hooks and
agent skills call it. For the short form where only the long one is on PATH: `alias svgward=evocaslab-svgward`.

## Commands

```bash
svgward check FILE...                      # one line per finding; exit 1 on any finding
svgward check --json FILE...               # one JSON object (schema_version 1)
svgward check --format check-result FILE... # one check-result/1 record per file
svgward fix FILE... [--out FILE]           # rewrite in place (or to --out, one file)
svgward fix --dry-run FILE...              # report what fix would remove; write nothing
svgward fix FILE --optimize [--svgo CMD]   # then run svgo and check again; CMD is `svgo --config svgo.config.mjs`
svgward agent-help                         # the contract: commands, exit codes, --json shapes
svgward check --profile animated FILE      # add one class's rules: profiles.md
svgward theme FILE... --map FROM=TO...     # recolour for a dark theme (a <style> block, or --replace)
```

[Class profiles](profiles.md) (`logo`, `icon`, `illustration`, `diagram`, `upload`, `animated`) add name, colour,
size and motion rules to the safety check; a repo picks them by path in `svgward.toml`.

In a clone without installing, `cargo run --quiet --bin svgward --` stands for `svgward`. A `v*` tag builds Linux, macOS and
Windows binaries in the `release` workflow (kept as workflow artifacts).

Exit codes: 0 clean (or every file fixed), 1 a finding or a refused file, 2 usage error or an input that cannot be read
(could not check). With several files, 2 wins over 1.

Other tools and when to pick one instead: [WHY.md](../WHY.md) (including
[when to pick vector or raster](../WHY.md#vector-or-raster)).

Policy: [policy.md](policy.md). Serving headers (CSP, `nosniff`) are the other half of the rule and are not
this tool's job. Design: [ARCHITECTURE.md](../ARCHITECTURE.md), [user stories](user-stories.md),
[decisions](decisions/), [changelog](../CHANGELOG.md).

## As a prek hook

The repository ships `.pre-commit-hooks.yaml` (hook `id: svgward`, run on SVG files), built by
[prek](https://prek.j178.dev/) from the pinned release tag:

```yaml
repos:
  - repo: https://github.com/evocaslab/svgward
    rev: v0.3.0
    hooks:
      - id: svgward
```

Upstream `pre-commit` cannot build that hook: it runs `cargo install --path .`, which a virtual workspace refuses.

## Use with AI agents

svgward ships what a coding agent needs: one skill, [skills/svgward/SKILL.md](../skills/svgward/SKILL.md) (Agent Skills
format, no scripts), and `svgward agent-help`, a plain-text page with every command, flag, exit code and `--json`
shape. Needs svgward 0.2.0 or newer.

```bash
npx skills add evocaslab/svgward
```

Or point the agent at `skills/svgward/SKILL.md` in a clone. `check` and `fix` take `--json`; every output carries
`schema_version` (now 1), bumped only when a key is removed, renamed or retyped. The agent should not install or
upgrade svgward itself: the user does.
