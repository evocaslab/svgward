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
  finding. `fix` drops the first four and writes the others in a form both read alike:
  - a comment that starts with `>` or `->` (it may hold commented-out markup, but no `<?` or doctype);
  - an element inside `<title>` or `<desc>`;
  - an attribute whose name differs from an earlier one only in case;
  - an XML declaration that is not written as XML 1.0 wants it;
  - a namespace prefix on an SVG element, and an XLink prefix other than `xlink`;
  - a character reference from `&#x80;` to `&#x9F;`;
  - a raw line break or tab in an `id`, a `#` link, an `attributeName`, or a CSS string or escape.
- Every attribute is checked as XML reads it and as HTML reads it; both must be safe.
- `fix` checks its own result. When that would be refused or have a finding, the file is refused, not fixed.
- Refused (not fixed, exit 1): a DOCTYPE with entities (XXE, billion laughs), a file that does not parse, over 1000
  attributes on one element, and the three limits:
  - over `USE_LIMIT` elements, in the file or after every `<use>`;
  - patterns, masks, clip paths and markers that expand to over `PAINT_LIMIT` elements. References count in attributes,
    animations, custom properties and sheets; a marker once per vertex; a sheet rule for every element that the last
    id, class or tag of its selector takes, or for every element when the selector cannot be read. A mask or a clip
    path counts again for every element below with `inherit`, and a pattern, mask, clip path or marker also gets what
    the elements around it set. It is an upper estimate: an inherited `fill` also counts below an element that sets
    its own. A file with over 250,000 references, or that takes over 250,000 steps to count, is refused too;
  - a root `width` or `height` (also `min-`, `inline-size`, `block-size`) over `SIZE_LIMIT` px, from its attributes, its
    style, a sheet or an animation. `%` counts as a container of 1000 px and `em` as 16 px; `calc()`, `min()`,
    `max()`, `clamp()` and `var()` are worked out, any other function is refused. A custom property or fallback that a
    size uses is refused when it cannot be read or is more than one part; keywords such as `auto` count as nothing.
    An animation that adds to a size is refused, whatever the numbers: on the root (or through a link) `by`,
    `additive="sum"` or `accumulate="sum"`; in CSS an `animation-composition` of the root other than `replace`, in a
    file whose sheets set a size. A CSS easing that overshoots (a `cubic-bezier()` with a y outside 0..1, or a
    `linear()` with an output outside 0..1 or with points that stop short of 0% or 100%) is refused where the root
    size can change (an animation, a sheet or a `var()` sets it), whatever the numbers; arguments that cannot be read
    count as overshooting. SMIL `keySplines` cannot overshoot. `zoom`, `scale` and `aspect-ratio` (also that of a
    `viewBox`) are not read.
- Serving headers (CSP, `X-Content-Type-Options: nosniff`) are the other half and belong to the server.
