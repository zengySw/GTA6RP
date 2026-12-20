# DreamRP — art direction «Afterglow»

*Послесвечение*: the light that stays in the sky after the sun has set. The city is
dark, the horizon still glows. A calm night interface where warmth appears only where
something matters: the button that starts the game, the progress of a download, the
current page.

## Mood

Cinematic, quiet, confident. A film frame between two black letterbox bars, not a
dashboard of equal-weight cards. One big image, one message, one action per screen.
Neon lives in the photographs; the interface itself stays restrained.

## Layout: the letterbox

```
┌ top bar 56 ─ logo · Главная Серверы Новости Загрузки ······ status · bell · gear · avatar · ─ □ × ┐  night-950
├ banner 44 (only when offline or a launcher update is ready) ─────────────────────────────────────┤
│   page («the frame»)                                                                  night-900   │
├ horizon line (1px hairline at rest · 2px progress while working) ───────────────────────────────┤
└ play dock 88 ─ [server ▾] │ title / detail ···· meter │ secondary │ [⋯] [ ИГРАТЬ ⟩ ] ─────────────┘  night-950
```

- **Play dock** (every signed-in page): the single home of the play control. Fixed
  geometry so nothing shifts between states: picker 272 · state text (flex) · meter 96
  · secondary slot 192 · ⋯ 48 · primary 288 (below 1180 px: 224 / 72 / 156 / 248). The
  secondary slot collapses only when the state has neither a secondary action nor a
  meter, so the meter never moves. Primary labels are ≤ 12 characters.
- Every state renders from one view-model (`src/play.ts` → Slint struct). States:
  NotInstalled, Detecting, NotFound, Verifying, UpdateAvailable (mandatory / optional),
  Downloading (+ Paused, + Interrupted: net · cdn · disk · signature · resumed on start),
  Installing/Applying, Moving, Ready (+ queue notice, + maintenance), Launching
  (3 stages, + Queue), Running, RepairRequired, Error (+ repeated → «Проверить»),
  Offline override.
- **Cancel/stop** is always a labelled ghost button in the secondary slot, never an
  icon-only square and never the primary. Destructive cancels confirm first.
- **Top bar**: four player pages. Settings and Help pages share one layout with a rail
  (Настройки: Игра · Загрузки · Лаунчер · Уведомления; Помощь: Диагностика · Правила ·
  Поддержка · О лаунчере). The account menu has «Помощь и поддержка».
- **Banners** under the top bar are informative only (offline, launcher update ready).
  The dock keeps the actions; the offline banner has no second retry button.
- One gutter (`--gutter = clamp(24px, 2.8vw, 56px)`) aligns logo, page content and dock.
  Page scrollers reserve the scrollbar (`scrollbar-gutter: stable`) and subtract it from
  their right padding (`.px-page`) so content always ends on the gutter.
- **One scroller per page.** No nested scroll areas (Servers detail, changelog and
  diagnostics all take natural height; the page scrolls as a whole when needed).

## Palette

| Token | Hex | Use |
|---|---|---|
| night-950 | `#07080C` | letterbox bars (top bar, dock), deepest wells, logs |
| night-900 | `#0C0E14` | page background |
| night-850 | `#11141C` | cards, panels |
| night-800 | `#161A24` | raised: popovers, toasts, rows inside cards |
| night-700 | `#1D2230` | controls, icon tiles |
| night-600 | `#282E3F` | pressed, selected segment, chart bars |
| line / line-strong | white 7% / 13% | hairlines, borders |
| fg / fg-2 | `#F5F1EA` / `#CFCAC2` | warm white text / secondary |
| mute | `#9A97A1` | captions, meta (≥ 6:1 on night) |
| dim | `#85838F` | quiet meta, placeholders (≥ 4.6:1 on night-800, AA) |
| disabled | `#6A6874` | disabled labels and skeleton text only, never content |
| **afterglow** | `#FFB35C → #FF7A59 → #FF4F7B` | the only brand colour |
| coral | `#FF7A59` | solid stand-in for the gradient: links, toggles, selected, bars |
| ok / warn / bad / info | `#4FDCAE` / `#F6B444` / `#FF5468` / `#8FB4FF` | functional only |

**Gradient rule:** one gradient *surface* per view, and it is the primary action
(dock primary, or the modal primary while the scrim covers the dock). 2px markers are
excepted: the horizon progress, the active nav underline, the rail/selected-row marker.
Everything else is flat: progress bars in cards, chart bars, dots, avatars are solid.
The gradient is for forward actions only (install, play, retry, restore, submit). Exit
and destructive actions use `danger` (tinted, never D-shaped).

Status colours always come with an icon or a word, never colour alone. Server moods
(below) live only inside photographs, never as UI dots.

## Typography

All OFL, bundled as TTF/OTF, Cyrillic-first. 12 sizes, nothing else:

| Token | Size | Face | Use |
|---|---|---|---|
| hero | clamp(48, 4.6vw, 92) | Unbounded 600 | Home title card |
| num | 56 | Unbounded 500 | big static numerals (hours played) |
| display | 40 | Unbounded 600 | auth headline |
| h1 | 34 | Unbounded 600 | page titles |
| title | 28 | Unbounded 600 | server name, featured news, dock meter |
| h2 | 22 | Onest 600 / Unbounded 500 for stats | card and modal titles |
| h3 | 17 | Onest 600 | section titles |
| lead | 16 | Onest 400 | hero lead, article lead; primary label (Unbounded caps) |
| ui | 15 | Onest 500–600 | nav, list titles, buttons lg |
| body | 14 | Onest 400 | body |
| small | 13 | Onest 400 | meta, helper, errors |
| cap | 12 | Onest 500 | chips, captions (floor) |

- **JetBrains Mono** for machine strings (paths, versions, IDs, logs, error codes) and
  for **every live counter** (dock meter, speed, downloaded size, files, ETA in the task
  card, countdowns, session timer, queue place). No `tabular-nums`, no `ss01`.
- Sentence case everywhere. Caps only for the primary label (Unbounded, tracking .02em).

## Shape language

- Radii by role: chip 6 · inner 8 (items inside a 12px control with 4px padding) ·
  thumb 10 · control 12 · control-lg 14 (48–56px controls) · card 16 · media 20 ·
  modal 22. Chart bars: 6 top / 2 bottom.
- **The D-shape** (primary only), per-corner radii written explicitly so Slint matches:
  xl/dock `14 left / 28 right` · lg `12 / 24` · md `10 / 20` · sm `8 / 16`.
- **The mark**: a «D» that is also a sun touching the horizon: full afterglow above
  y = 19, half-strength reflection below y = 21. Minimum size 28px.
- **The horizon line**: the dock's top edge. Hairline at rest, tinted by state
  (warn/bad/running), 2px progress while working (afterglow; white 35% when paused;
  warn/bad when interrupted). The Downloads key-art band repeats it as a second horizon.
- Borders are solid (no dashed). Toggles: 40×24 track, 18px warm-white knob.
- Minimum hit area 32px: segmented items, toast close, icon buttons, text links
  (padding, not font size). Toggle rows are switches as a whole row.

## Imagery

- Photographs are full-bleed and carry the colour; chrome never competes.
- **A Shot** = one intentional crop: `focus` (x% y%) + `zoom` around it + optional
  `mood`. Server and news crops of the same file differ in subject (e.g. Sunset = the
  hotel facade, Flamingo Noir = a 1.9× crop of the neon sign).
- **Reuse rules**: the season hero (`hero.jpg`) appears only on Home and as the
  Downloads letterbox band (it is the version's key art). Never a server, news or auth
  image. Each server owns exactly one photo. Auth uses the bridge photo (the road into
  the city).
- **Server moods** (sky veil, `moodVeil()`: linear 160°, mood 42% → 14% → clear at 64%):
  Sunset rose `#FF5C8A` · Midnight indigo `#6D7CFF` · Harbor gold `#FFB547` ·
  Coral Keys teal `#2FD3C9` · Mangrove moss `#8FD45E` · Ember red `#FF4D3D`.
- Grades (plain linear gradients): `grade-left` (text on the left), `grade-left-wide`
  (featured news), `grade-bottom` (dissolve into the dock), `grade-card` (headline at
  the bottom of a tile), `grade-band` (Downloads band into night-900), `grade-top`.
- Text on photos sits on a veil or on a solid translucent surface (night-950 78%):
  chips, the event ticket, the first-run steps strip. Never on raw image.

### Key art to commission (replaces the 8 placeholder files)

All images must be original, licensed, free of third-party game assets, logos and
trademarks. Export JPEG/WebP q85, sRGB. Sizes are the minimum; 2× of the largest
on-screen size at 150% Windows scaling.

| # | Asset | Min size | Composition notes |
|---|---|---|---|
| 1 | Season 2 key art «Неоновый прилив» | 3840×2160 (≥ 2880×1620) | Subject at 55–85% x; clean, darker sky top-left for the title; nothing important in the bottom 28% (news strip + dock); no car or subject at the bottom-right. Also used as a 168px letterbox band, so the 40–60% y strip must read on its own. |
| 2–7 | One per server: Sunset, Midnight, Harbor, Coral Keys, Mangrove, Ember | 2880×1620 each | Subject centred so a 1:1 thumbnail (56px) and a 2.3:1 header both work. Each in its mood hue (rose, indigo, gold, teal, moss, red). Sunset must not look like the season art. |
| 8–13 | One per news story (6 now, then per article) | 2400×1350 | Subject in the right half (featured layout keeps text on the left 520px). |
| 14 | Auth key art | 2880×2160 (4:3) | Subject centre-right; left third dark (gradient from the form column). |
| 15 | Default avatar | 512×512 | Neutral, not a real person. |

## Motion

- Easing `cubic-bezier(.22,1,.36,1)`. Hover 150 ms, page enter 280 ms (fade + 8px rise),
  modal 320 ms (fade + 2% scale), toast 360 ms (rise).
- Progress updates ≤ 6/s (PLAN.md). Width transitions 300 ms.
- No infinite decorative loops. Functional loops only: spinner, indeterminate scan,
  skeleton breathing.

## Feedback rules

- Toasts: 5.2 s, timer held while hovered/focused; warnings and errors with an action
  persist until closed (`role="alert"`).
- Modals: focus moves to the safe default (`data-autofocus`) or the last action, Tab is
  trapped, Esc closes, focus returns to the trigger, `aria-labelledby` = title.
- No fake success: actions that leave the launcher (Discord application, rules, site)
  are labelled with ↗ and do not toast «sent».

## Slint portability

- Load-bearing visuals are solid/linear/radial fills, rounded rects with per-corner
  radii, solid borders, drop shadows, clipped images, opacity, translate/scale. No
  backdrop blur, blend modes, CSS filters, gradient text, masks, dashed borders or inset
  highlights. Hover on the gradient = a lighter set of stops (`bg-afterglow-hi`).
- **Crop helper** (Rust, for `Image.source-clip-*`): given source size `(sw, sh)`, target
  `(tw, th)`, focus `(fx, fy)` in 0..1 and `zoom ≥ 1`:
  `scale = max(tw/sw, th/sh) * zoom; cw = tw/scale; ch = th/scale;
  cx = clamp(fx*sw - fx*cw, 0, sw-cw); cy = clamp(fy*sh - fy*ch, 0, sh-ch)`.
- Live counters use JetBrains Mono, so widths are stable without OpenType features.
- Multi-line clamps (2–3 lines) need Slint's `overflow: elide` on wrapped text; check
  the target version, otherwise cap by height.
- The prototype measures the native scrollbar to keep the gutter; Slint scrollbars
  overlay content, so `.px-page` maps to plain gutter padding.
- **Slint attribution**: About → «Открытые компоненты» reserves a 240×64 block for the
  `AboutSlint` («Made with Slint») widget required by the royalty-free licence. The
  prototype draws a placeholder with that wording; the port renders the real widget.
- The dev-only demo-states menu (`?dev`) is not part of the product and is not ported.

## Snapshot hooks

See the header of `scripts/snap.sh` for every URL param (`page`, `phase`, `interrupt`,
`modal`, `pick`, `menu`, `auth`, `autherr`, `toast`, `net`, `loading`, `selfupdate`, …).
