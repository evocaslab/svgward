# Why svgward

An SVG is XML that can hold scripts, event handlers, external fetches and hidden metadata. A blocklist misses new
tricks. `svgward` checks SVG files by an allowlist: `check` reports everything outside it and fails the build, `fix`
removes it or refuses the file.

## When not to use it

- Your server cleans uploads as they arrive. Call a sanitiser library in your language instead of a subprocess.
- You can turn every upload into PNG on ingest, for example with [resvg](https://github.com/linebender/resvg). Pixels
  carry no script.
- You only want smaller files from your own designers. Use an optimizer.
- You must read SVG from a pipe. `svgward` takes file paths.

## Compared with

Checked on 2026-12-31.

| Alternative | Best at | Pick it instead when |
| --- | --- | --- |
| [svg-hush](https://github.com/cloudflare/svg-hush) | An allowlist filter in Rust, as a library and a small command that reads stdin and writes stdout | You clean untrusted uploads in a service or a pipe and do not need a list of findings |
| [DOMPurify](https://github.com/cure53/DOMPurify) | XSS sanitising of HTML, MathML and SVG in JavaScript | The SVG goes into the DOM of a JavaScript application |
| [svg-sanitizer](https://github.com/darylldoyle/svg-sanitizer) | Sanitising in PHP, with limits on `<use>`; also has a scanner script | Your upload backend is PHP |
| [svgcheck](https://github.com/ietf-tools/svgcheck) | Checking and repairing SVG against the profile for RFC documents (RFC 7996) | Your SVGs go into Internet-Drafts or RFCs |
| [SVGLint](https://github.com/simple-icons/svglint) | Style rules for SVG files that you write yourself, from a file or stdin | You keep an icon set to your own rules, and the files are trusted |
| [SVGO](https://github.com/svg/svgo) | Making files smaller; has plugins such as `removeScripts` | The files are trusted and size is the goal |

In Go, [pbcsvgsanitize](https://pkg.go.dev/go.privatebychoice.com/pbcsvgsanitize) is an allowlist library with a small
`stdin` to `stdout` command.

Two parts are why `svgward` exists: one static command that a hook or CI can run both as a `check` with findings and
exit codes and as a `fix` with `--dry-run` and `--json`, and class profiles (icon, logo, upload and others, chosen in
`svgward.toml`) on top of the safety allowlist. No tool above was found to do both. With `fix --optimize` it works
together with SVGO and checks the result again.

## What stays out

`svgward` checks and rewrites SVG files, with no network code. Serving headers, such as `Content-Security-Policy` and
`nosniff`, rendering to pixels and sanitising HTML belong elsewhere.

## Sources

Opened on 2026-12-31:

- [svg-hush](https://github.com/cloudflare/svg-hush), its README and the
  [command's source](https://github.com/cloudflare/svg-hush/blob/main/src/main.rs).
- [DOMPurify](https://github.com/cure53/DOMPurify), [svg-sanitizer](https://github.com/darylldoyle/svg-sanitizer),
  [svgcheck](https://github.com/ietf-tools/svgcheck), [SVGLint](https://github.com/simple-icons/svglint), their READMEs.
- [SVGO](https://github.com/svg/svgo) and its [plugins](https://github.com/svg/svgo/tree/main/plugins).
- [pbcsvgsanitize](https://pkg.go.dev/go.privatebychoice.com/pbcsvgsanitize) and its
  [command](https://pkg.go.dev/go.privatebychoice.com/pbcsvgsanitize/cmd/svgsanitize).
- [resvg](https://github.com/linebender/resvg).

The candidates came from web research and from GitHub repository searches for "svg sanitizer cli", "svg security scanner check
scripts" and "svg sanitize rust". Only pages that were opened are
listed. Other tools may exist.
