# SVG safety policy

The rules the tool enforces (copied from HQ's SVG practice when the tool moved here; HQ keeps the comparison research).

- Allowlist, not denylist: an element, attribute or namespace that is not listed is a finding and `fix` drops it.
- Links (`href`, `xlink:href`, `url(...)`) may point only inside the file (`#id`). `<a>` may also link to http(s) or
  mailto. `<image>` may embed a `data:` PNG, JPEG, GIF or WebP.
- CSS may not `@import`, name a resource outside the file (`url()`, `src()`, the image functions), or declare
  `@font-face`. Inside those functions only listed functions may appear, so no `var()`. This holds for `style`
  and for every other attribute a browser reads as CSS. A `<style>` element holds text and comments, no elements.
- Refused (not fixed, exit 1): a DOCTYPE with entities (XXE, billion laughs), a `<use>` expansion over `USE_LIMIT`, a
  size over `SIZE_LIMIT` px, a file that does not parse.
- Serving headers (CSP, `X-Content-Type-Options: nosniff`) are the other half and belong to the server.
