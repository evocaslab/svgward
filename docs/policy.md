# SVG safety policy

The rules the tool enforces (copied from HQ's SVG practice when the tool moved here; HQ keeps the comparison research).

- Allowlist, not denylist: an element, attribute or namespace that is not listed is a finding and `fix` drops it.
- Links (`href`, `xlink:href`, `url(...)`) may point only inside the file (`#id`). `<a>` may also link to http(s) or
  mailto. `<image>` may embed a `data:` PNG, JPEG, GIF or WebP.
- CSS may not `@import`, name a resource outside the file (`url()`, `src()`, the image functions), or declare
  `@font-face`. Inside those functions only listed functions may appear, so no `var()`. This holds for `style`
  and for every other attribute a browser reads as CSS. A `<style>` element holds text and comments, no elements,
  and no `</`.
- A file may be inlined in a page, where the HTML parser reads it, so what the two parsers read differently is a
  finding: a comment that starts with `>` or `->`, an element inside `<title>` or `<desc>`, a namespace prefix on the
  root (`<svg:svg>`; `fix` writes it without one). A comment may hold commented-out markup, but no `<?` or doctype.
- Refused (not fixed, exit 1): a DOCTYPE with entities (XXE, billion laughs), a `<use>` expansion over `USE_LIMIT`,
  patterns, masks, clip paths and markers that expand to over `PAINT_LIMIT` elements, a size over `SIZE_LIMIT` px in
  any unit, a file that does not parse. References from a `<style>` sheet are not counted.
- Serving headers (CSP, `X-Content-Type-Options: nosniff`) are the other half and belong to the server.
