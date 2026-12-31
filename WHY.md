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

## Vector or raster

A vector image (SVG) is an XML document that describes geometric shapes, paths, curves and text
([W3C SVG 2 Introduction](https://www.w3.org/TR/SVG2/intro.html)). A raster image (PNG, JPEG, WebP, AVIF) stores a
fixed grid of coloured pixels
([W3C PNG](https://www.w3.org/TR/png-3/),
[MDN Image types](https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Image_types)).

Pick **vector (SVG)** for logos, icons, diagrams and charts
([MDN Image types](https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Image_types)):

- **Sharp at any size.** Geometry is drawn at the display's resolution instead of stretching a pixel grid
  ([W3C SVG 2 Introduction](https://www.w3.org/TR/SVG2/intro.html),
  [MDN Vector graphics](https://developer.mozilla.org/en-US/docs/Learn/HTML/Multimedia_and_embedding/Adding_vector_graphics_to_the_web)).
- **Small for geometric shapes.** A few paths take hundreds of bytes and replace separate pixel exports for each screen
  density
  ([MDN Vector graphics](https://developer.mozilla.org/en-US/docs/Learn/HTML/Multimedia_and_embedding/Adding_vector_graphics_to_the_web)).
- **Searchable and read aloud.** `<text>`, `<title>` and `<desc>` stay real text in the DOM, exposed to search and
  assistive technology ([W3C SVG 2 Text](https://www.w3.org/TR/SVG2/text.html),
  [W3C SVG-AAM](https://www.w3.org/TR/svg-aam-1.0/)).
- **Themes by CSS.** Fills and strokes follow CSS rules such as `currentColor` and
  `@media (prefers-color-scheme: dark)` ([W3C SVG 2 Styling](https://www.w3.org/TR/SVG2/styling.html),
  [MDN SVG and CSS](https://developer.mozilla.org/en-US/docs/Web/SVG/Tutorials/SVG_from_scratch/SVG_and_CSS)), as in
  `brand/logo-mark.svg` and `brand/logo-mark-mono.svg`.
- **Readable diffs.** Because SVG is XML text ([W3C SVG 2 Introduction](https://www.w3.org/TR/SVG2/intro.html)),
  version control shows which path, colour or label changed (`cat brand/logo-mark.svg`).

Pick **raster** for photos, textures and screenshots. Continuous tones and dense pixel detail compress far better as
pixel grids (AVIF, WebP or JPEG for photos; PNG for lossless screenshots and sharp UI captures) than as thousands of
vector paths
([MDN Image types](https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Image_types),
[MDN Vector graphics](https://developer.mozilla.org/en-US/docs/Learn/HTML/Multimedia_and_embedding/Adding_vector_graphics_to_the_web)).

Vector carries two costs:

- **It is a document a browser can run.** SVG defines `<script>`, DOM event handlers, CSS and external references
  ([W3C SVG 2 Interactivity](https://www.w3.org/TR/SVG2/interact.html),
  [W3C SVG 2 Styling](https://www.w3.org/TR/SVG2/styling.html)). Opened as a document or inlined in HTML, a browser
  can run its scripts. That is why `svgward` exists. If you do not need vector features, turning untrusted uploads into
  PNG removes the scripts for the reader; the converter still reads the hostile file, so limit its time and memory.
- **Detail makes it larger and slower.** Every path adds markup to parse and geometry to rasterise, so a very detailed
  SVG can be larger and slower to render than a PNG
  ([MDN Vector graphics](https://developer.mozilla.org/en-US/docs/Learn/HTML/Multimedia_and_embedding/Adding_vector_graphics_to_the_web)).

In this repository, the scalable, light/dark-themed mark (`brand/logo-mark.svg`) is 468 bytes,
`brand/logo-full-en.svg` keeps its wordmark as `<text>` in 760 bytes, and `brand/generated/banner.svg` converts every
letter to vector paths and grows to 13,663 bytes. Measure them alongside the pre-rendered PNG exports of the same mark
(32×32, 512×512 and 1024×1024):

```bash
wc -c brand/logo-mark.svg brand/logo-full-en.svg brand/generated/banner.svg \
  brand/generated/png/favicon-32.png brand/generated/png/icon-512.png brand/generated/png/avatar-1024.png
```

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
- W3C [SVG 2](https://www.w3.org/TR/SVG2/) ([Introduction](https://www.w3.org/TR/SVG2/intro.html),
  [Styling](https://www.w3.org/TR/SVG2/styling.html), [Text](https://www.w3.org/TR/SVG2/text.html),
  [Interactivity](https://www.w3.org/TR/SVG2/interact.html)),
  [SVG Accessibility API Mappings 1.0](https://www.w3.org/TR/svg-aam-1.0/) and
  [PNG (Third Edition)](https://www.w3.org/TR/png-3/).
- MDN [Image file type and format guide](https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Image_types),
  [Adding vector graphics to the web](https://developer.mozilla.org/en-US/docs/Learn/HTML/Multimedia_and_embedding/Adding_vector_graphics_to_the_web)
  and [SVG and CSS](https://developer.mozilla.org/en-US/docs/Web/SVG/Tutorials/SVG_from_scratch/SVG_and_CSS).

The candidates came from web research and from GitHub repository searches for "svg sanitizer cli", "svg security scanner check
scripts" and "svg sanitize rust". Only pages that were opened are
listed. Other tools may exist.
