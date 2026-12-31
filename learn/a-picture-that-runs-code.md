# A picture that runs code

## Why an SVG can run code

An SVG is not a grid of pixels like a PNG or JPEG. It is an XML document, and the SVG format allows `<script>`
elements and event-handler attributes such as `onload` alongside shapes like `<rect>` and `<circle>`.

In an `<img>`, browsers may disable an SVG's scripts
([MDN: SVG as an image](https://developer.mozilla.org/en-US/docs/Web/SVG/Guides/SVG_as_an_image)). That limit does not
apply when the file is opened directly or through `<iframe>`, `<object>` or `<embed>`, or when it is inlined into an
HTML page. Opening an image URL in a new tab is enough to run any script or handler inside the file.

`svgward` checks SVGs against an allowlist ([policy](../docs/policy.md)): any element, attribute or namespace outside
the allowlist is a finding, and `fix` removes it.

## One bad file

[bad.svg](bad.svg) draws a blue rounded square with a white circle, and hides two pieces of active code inside it: an
`onload` handler on `<svg>` and a `<script>` element.

```xml
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" onload="alert(1)">
  <script>alert(1)</script>
  <rect width="64" height="64" rx="12" fill="#2563eb" />
  <circle cx="32" cy="32" r="14" fill="#ffffff" />
</svg>
```

Run `svgward check` on it:

```bash
svgward check learn/bad.svg
```

Output (exit code `1`):

```text
learn/bad.svg: <svg> handler onload
learn/bad.svg: element <script>
svgward: 1 files, 1 with findings
```

## One good file

[good.svg](good.svg) draws the same picture using only allowlisted elements and attributes:

```xml
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect width="64" height="64" rx="12" fill="#2563eb" />
  <circle cx="32" cy="32" r="14" fill="#ffffff" />
</svg>
```

Run `svgward check` on it:

```bash
svgward check learn/good.svg
```

Output (exit code `0`):

```text
svgward: 1 files, 0 with findings
```

## The fix

`svgward fix` drops everything outside the allowlist and checks the result before writing it. Use `--out` to write a
clean copy without changing the original (or omit `--out` to rewrite the file in place):

```bash
svgward fix learn/bad.svg --out fixed.svg
```

Output (exit code `0`):

```text
learn/bad.svg: fixed, removed 2
```

Checking the written file reports no findings:

```bash
svgward check fixed.svg
```

Output (exit code `0`):

```text
svgward: 1 files, 0 with findings
```

The cleaned `fixed.svg` keeps the shapes and matches [good.svg](good.svg).

Inputs that cannot be made safe by dropping parts—such as XML entity declarations or expansion bombs—are refused
instead of rewritten. Serving headers (`Content-Security-Policy`, `X-Content-Type-Options: nosniff`) are the other half
of serving untrusted SVGs; see [docs/policy.md](../docs/policy.md).
