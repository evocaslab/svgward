# Class profiles

`svgward check` always applies the safety allowlist ([policy](policy.md)). A profile adds the rules of one kind of SVG.
Its findings start with the profile's name, for example `logo: no viewBox`.

```bash
svgward check --profile logo brand/logo.svg
```

## Choosing by path: `svgward.toml`

`check` reads `svgward.toml` in the directory it runs in (the repo root for a hook). The first entry with a matching
glob wins; `*` and `?` stay inside one path part, `**` crosses parts. A file no entry matches gets the safety rules
only. `--profile` wins over the entry's profile; the entry's other settings still apply.

```toml
[[rules]]
paths = ["brand/**/*.svg"]
profile = "logo"

[[rules]]
paths = ["docs/diagrams/**/*.svg"]
profile = "diagram"
served_as_image = true          # shown only in <img>, so <script> may stay
max_bytes = 204800              # instead of the profile's budget
durations_ms = [200, 2000]      # instead of the default animation cycle lengths
```

## Rules

| Rule | logo | icon | illustration | diagram | animated | upload |
| --- | --- | --- | --- | --- | --- | --- |
| Size budget (KiB) | 10 | 2 | 50 | 100 | 15 | 1024 |
| `viewBox` with a positive size | yes | yes | yes | yes | yes | |
| `aria-hidden="true"`, or a name | with `role="img"` | yes | with `role="img"` | with `role="img"` and `<desc>` | with `role="img"` | |
| Colour follows the page | `currentColor` or `prefers-color-scheme` | `currentColor` | | also `var(--…)` | `currentColor` or `prefers-color-scheme` | |
| No fixed `width`/`height`, `<text>` or `<image>` | yes | yes | | | | |
| `<script>` | no | no | no | with `served_as_image` | no | no |
| Motion rules, when the file moves | yes | yes | yes | yes | yes | |

A `logo` or `animated` file with `dark` or `light` as a part of its name (`mark-on-dark.svg`) is a variant for one
background and keeps fixed colours.

`served_as_image` (or `--served-as-image`) is a statement by the repo that svgward cannot verify: such a file must never
be inlined or opened as a document. Its handlers and outside links stay findings, and `fix` still removes the script.

## Motion rules

- A CSS animation or transition needs an `@media (prefers-reduced-motion: …)` rule.
- SMIL (`<animate>` and friends) is a finding: CSS cannot stop it.
- No endless loop: a loop over 5 s needs an end.
- A cycle under 333 ms may not run more than 3 times.
- A cycle length is one of 0.1, 0.15, 0.2, 0.3, 0.4, 0.5, 1, 1.5, 2, 3, 4 or 5 s, unless `durations_ms` says otherwise.
- Keyframes animate only `transform` (or `translate`, `rotate`, `scale`), `opacity`, `fill-opacity` and
  `stroke-opacity`; they may also set `animation-timing-function`.

## Limits

This is a lint of what the file declares, not a rendering. It resolves custom properties but does not compute the
cascade, does not count flashes made by many steps inside one long cycle, does not measure contrast, and cannot tell
whether a `<title>` is accurate.
