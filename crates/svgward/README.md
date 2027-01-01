# evocaslab-svgward

svgward checks or sanitises SVG files by an allowlist: no scripts, event handlers, external fetches or entities.

The crate is not published on a package registry yet. Install it from a clone:

```bash
git clone https://github.com/evocaslab/svgward
cd svgward
cargo install --locked --path crates/svgward   # installs `svgward` and `evocaslab-svgward`
svgward check FILE...
svgward fix --dry-run FILE...
```

Documentation: <https://github.com/evocaslab/svgward#readme>

Code is dual licensed under MIT or Apache-2.0, at your option. The name and logo are not licensed:
[TRADEMARKS.md](https://github.com/evocaslab/svgward/blob/main/TRADEMARKS.md).
