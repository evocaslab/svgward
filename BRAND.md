# Brand book

The brand kit lives in [`brand/`](brand/), copied from HQ's tool brand kits.

- **Name:** chosen by the maintainer on 2026-11-23 (hq#175). The one source for the name and brand strings is
  [`brand/brand.config.json`](brand/brand.config.json) (`product`). Other files repeat the name only where a sentence
  needs it. The GitHub repo is `evocaslab/svgward`, the package `evocaslab-svgward`, the command `svgward`. Registry
  names are not reserved yet; that is the maintainer's step.
- **Colours, fonts, contrast pairs:** [`brand/brand.yaml`](brand/brand.yaml).
- **Visual book:** [`brand/brand-book.html`](brand/brand-book.html), self-contained.
- **Assets:**
  - logos: `brand/logo-mark.svg`, `logo-mark-mono.svg`, `logo-mark-animated.svg`, `logo-full.svg`, `logo-full-en.svg`
  - favicon: `brand/favicon.svg`
  - banners, heroes and social cards: `brand/images/`
  - fonts: Inter, OFL-1.1, `brand/fonts/` with its licence
- **To rename:**
  1. Change `product` in `brand/brand.config.json`.
  2. Change the `<text>` in `brand/logo-full*.svg`.
  3. Change the name lines in `brand/brand.yaml`.
  4. Run `svgward check brand/*.svg brand/images/*.svg`; it must report no findings.
- **Do not invent:** new logos or colours are made in the HQ kit and copied here, not drawn in this repo.

## English

**Audience.** Developers of products that accept SVG from users or third parties (uploads, brand kits, icon sets) and
need to know a file cannot run code or fetch anything.

**Positioning.** svgward checks and sanitises an SVG by allowlist: an element, attribute or namespace that is not listed
is a finding. It names each finding with its file, can rewrite the file to the safe subset, and can run svgo afterwards
and check again. It does not set serving headers (CSP, `nosniff`); that is the other half of the rule.

**Mission.** svgward checks and sanitises SVG by allowlist, so an uploaded file cannot run code.

**Vision.** Every SVG a product accepts passes one check that explains each finding.

**Values.**

1. **Allowlist, not denylist.** What is not listed is refused.
2. **Explained.** Every finding names the rule and the place.
3. **Small.** One binary, no network, no runtime.
4. **Honest.** It says what it does not cover.

**Tagline.** Every SVG, by allowlist.

**Voice.** Plain and exact. A finding is a sentence with the file and the rule.

| Do | Do not |
| --- | --- |
| Write "logo.svg: attribute onload is not allowed" | Write "unsafe content detected" |
| Say what was removed by `fix` | Silently rewrite a file |
| Keep the wordmark lower-case, bold | Stretch, outline, shadow or recolour the mark |

**It is not** a serving-header tool and not an antivirus.

**Mark.**

- A shield (the ward) holding one SVG path: a white Bezier curve with a dark anchor node on it, the one element let
  through. Teal shield, no tile.
- It reads at 16 px; `brand/favicon.svg` has a heavier stroke.
- Dark theme (`prefers-color-scheme`): the shield turns light teal and the curve dark.
- The mono version is the outline, curve and node in `currentColor`.

**Animated mark.** `brand/logo-mark-animated.svg` is under 6 KB, with no script and no external reference.

- The curve draws itself, then the node lands on it: once, in 1.35 s, ending as the still mark.
- With `prefers-reduced-motion: reduce` the still mark shows at once.
- The static fallback is `brand/logo-mark.svg`: use it in a `<picture>` or where animation is not wanted.

**Colour.** One saturated primary (teal, `#0B7A6B` light, `#5FD3C0` dark) with a contrast-tested pair in each theme.
Flat fills, no gradients. Different hue from folio (rust) and brandforge (indigo) so the three tools are told apart.

**Type.** Inter (OFL-1.1), Latin and Cyrillic, self-hosted; the same family as folio and brandforge.

## Українською

**Аудиторія.** Розробники продуктів, що приймають SVG від користувачів чи третіх сторін (завантаження, брендкіти,
набори іконок) і мають знати, що файл не виконає код і нічого не завантажить.

**Позиціювання.** svgward перевіряє й очищає SVG за списком дозволеного: елемент, атрибут чи простір імен поза списком
є знахідкою. Кожна знахідка має рядок; `fix` переписує файл до безпечної підмножини, за потреби запускає svgo і
перевіряє ще раз. Заголовки відповіді (CSP, `nosniff`) — друга половина правила, не цього інструмента.

**Місія.** Перевіряє й очищає SVG за списком дозволеного, щоб завантажений файл не міг виконати код.

**Бачення.** Кожен SVG, який приймає продукт, проходить одну перевірку, що пояснює кожну знахідку.

**Цінності.**

1. **Список дозволеного.** Чого немає в списку, те заборонено.
2. **Пояснено.** Кожна знахідка називає правило й місце.
3. **Мало.** Один виконуваний файл, без мережі.
4. **Чесно.** Каже, чого не покриває.

**Гасло.** Кожен SVG — за списком дозволеного.

**Голос.** Просто й точно. Знахідка — це речення з файлом і рядком.

**Знак.**

- Щит (варта) з одним SVG-контуром: біла крива Безьє з темним вузлом на ній (єдиний пропущений елемент). Бірюзовий щит
  без плитки.
- Читається на 16 px; `brand/favicon.svg` має товщий штрих.
- У темній темі щит світло-бірюзовий, крива темна.
- Одноколірний варіант — контур щита, крива й вузол у `currentColor`.

**Анімований знак.** `brand/logo-mark-animated.svg` важить до 6 КБ, без скриптів і зовнішніх посилань.

- Крива малюється, вузол лягає на неї: один раз за 1,35 с, далі нерухомий знак.
- `prefers-reduced-motion` вимикає анімацію.
- Статичний запасний варіант — `brand/logo-mark.svg`.

**Колір.** Один насичений основний колір (бірюзовий, `#0B7A6B` світлий, `#5FD3C0` темний) із перевіреною за контрастом
парою в кожній темі. Інший відтінок, ніж у folio (іржавий) і brandforge (індиго).

**Шрифт.** Inter (OFL-1.1), латиниця й кирилиця, свій хостинг; та сама родина, що й у folio та brandforge.
