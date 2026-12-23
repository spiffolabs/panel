# Spiffo Panel — Design System & UX Brief

## Personality

A rugged survival control room built by people who actually run servers.
Quiet, tactile, high-signal. The interface takes its palette from Project
Zomboid: cold graphite, dried blood, rust, olive and khaki. Never generic
"bootstrap admin", never neon rainbow. Spiffo is a raccoon: mischievous,
resourceful, always rummaging through your save files.

Voice: short, direct, functional. UI copy is localized in Russian (default) and
English; Russian is the primary product locale. No lorem ipsum.

## Palette (CSS variables, Tailwind theme)

Cold graphite separates shell, cards, inputs and menus; dried blood is the
strongest identity and state accent, rust is reserved for primary actions,
olive for healthy/survival state, khaki for admin/equipment, cyan for live
network information.

```
--pz-bg             #0d1111   page graphite / shell
--pz-surface        #171b1b   cards, panels, sidebar
--pz-surface-raised #242a28   hover / nested / menus
--pz-surface-inset  #080c0c   inputs, terminal wells, editors
--pz-border         #3b4541
--pz-border-strong  #69746c
--pz-text           #f4f0e5
--pz-text-muted     #c6cbc2
--pz-text-faint     #a5ada4
--pz-blood          #812d32   dried blood: identity, active, danger
--pz-blood-hi       #df706c   readable blood text, icons, hover
--pz-blood-deep     #4b1d22   blood panels / incident washes
--pz-blood-wash     rgba(129, 45, 50, 0.14)
--pz-rust           #c85b35   primary action (“do this”)
--pz-rust-hi        #ec8050   rust hover / focus
--pz-olive          #788d4e   healthy / survival state
--pz-olive-hi       #b2c978
--pz-khaki          #b99a72   admin, operator, equipment
--pz-warning        #d8aa54   pending / warning
--pz-info           #83b5b2   live / network
--pz-overlay        rgba(4, 7, 7, 0.86)
--pz-focus          #e47a49
```

Compatibility aliases stay mapped in `frontend/src/style.css` and
`frontend/tailwind.config.ts`: `orange`/`rust` → rust, `lime`/`success` →
olive-green, `cyan`/`info` → muted blue-green, `amber`/`warning` → amber,
`red`/`blood`/`danger` → dried blood, `violet`/`admin`/`khaki` → khaki.
Primary rust buttons use warm white `#fff7ef`; danger buttons use `#fff4ee`.
`text-faint` is only for metadata; secondary copy uses `text-muted`.

### Blood usage rules

Blood occupies roughly 5–8% of visible accent surface on a healthy screen and
15–20% on incident/restore/danger screens. It must be visible on every
operational screen without becoming a red soup.

- **Active navigation**: 4px blood rail on the left, `bg-blood/[0.12]` wash,
  blood-hi icon; label stays primary ink.
- **Page identity**: 24×3px blood section marker above every page title.
- **Operational cards**: 4px condition rail (blood healthy/offline, rust while
  lifecycle pending, amber warning, linehi stopped). Diagnostic panels use a
  blood-washed icon tile.
- **Selected states**: tabs, category rows, filters, palette active row, and
  pagination use blood wash + blood border/rail.
- **Timeline spine**: activity feed connector is blood-tinted; operator events
  are rust, healthy events olive, critical events bright blood.
- **Semantic danger**: stop, ban, kick, remove, restore-risk, failed jobs,
  validation errors and offline states use blood fills/outlines/deep panels.
- **Never**: ordinary hover, all icons, decorative background noise, or both
  the primary CTA and danger action in the same blood fill.

Rust = “do this”. Blood = “this is active, damaged, or dangerous”.

## Typography

`Inter Variable` (full Cyrillic) for UI copy, headings, controls and tables;
`JetBrains Mono Variable` (Cyrillic-capable) for logs, IDs, ports, config keys,
command input and metrics; `Space Grotesk Variable` only for the Latin brand
wordmark. All bundled via `@fontsource-variable/*` so the panel works offline.

| Role | Desktop | Mobile | Weight |
|---|---:|---:|---:|
| Page title | 30px | 26px | 600, -0.02em |
| Page description | 15px | 14px | 400 |
| Section heading | 18px | 17px | 600 |
| Card / panel title | 15px | 15px | 600 |
| Body copy | 16px | 15px | 400 |
| Form label | 14px | 14px | 500 |
| Form help / metadata | 13px / 12px | 13px / 12px | 400 |
| Navigation | 14px | 14px | 500 |
| Table body / head | 14px / 12px | 14px / 12px | 400 / 600 |
| Technical values | 14px mono | 13px mono | 500 |
| Console logs | 13px / 1.55 | 13px / 1.55 | 400 |
| Badges / status pills | 12px | 12px | 600 |
| Buttons | 14px | 14px | 500 |
| Inputs | 15px | 16px | 400 |

No readable content below 12px. Reserve 12px for genuine metadata, table heads
and console timestamps; labels, body and controls stay 13–16px. Do not apply
`uppercase` to localized Russian copy or excessive letter-spacing (>0.08em) to
labels.

Utility classes in `style.css`: `.page-title`, `.section-heading`,
`.card-title`, `.body-copy`, `.label`, `.meta`, `.technical-value`, `.log-copy`,
`.eyebrow`, `.table-head`, `.section-marker`, `.control-rail*`,
`.operational-header` / `.operational-header`, `.inset-well`, `.incident-band`,
`.status-strip`, `.blood-hatch`, `.heartbeat-mark`.

## Structure & surfaces

- 1px borders; 4px compact controls, 8px cards/panels, 10px dialogs/drawers.
- Condition rails: 4px on summary/runtime/danger cards; incident bands use a
  left blood rail and `animate-incident-in` (220ms, no shake).
- Terminal wells (`.inset-well`) for logs, commands, raw config, diagnostics.
- Hover raises contrast with surface-raised; shadows are subtle depth only
  (`0 1px 2px` cards, `0 18px 44px` overlays). No glassmorphism or glow loops.
- Static diagonal blood hatch is limited to hero/identity blocks (login, setup,
  welcome); never applied as global background noise.

## Motion

Composited transforms and opacity only, restrained and operational.

Tokens: `--motion-instant 100ms`, `--motion-fast 140ms`, `--motion-base 180ms`,
`--motion-panel 220ms`, `--motion-page 260ms`, `--motion-incident 320ms`;
easings `standard cubic-bezier(0.2,0,0,1)`, `emphasized
cubic-bezier(0.16,1,0.3,1)`, `exit cubic-bezier(0.4,0,1,1)`.

- Page transition: opacity + 6px translate, 220ms enter / 100ms leave.
- Staggered reveal (`stagger-grid`): 180ms, 24ms stagger capped at 160ms.
- Sidebar active rail draws `scaleY(0→1)` over 150ms; active wash fades 140ms.
- Incident bands enter with -5px translate + opacity over 220ms; rails draw
  320ms; never shake.
- Heartbeat mark beside live SSE status sweeps a blood highlight on new events
  (1.2s, no layout shift, capped to one sweep per render).
- Console: new rows get a 500ms blood/rust arrival tint; no per-row movement.
- Modal/palette 180ms scale `.985→1`; drawer 220ms from right; dropdown/tooltip
  100–140ms. Toasts 180ms enter / 120ms exit.
- `prefers-reduced-motion: reduce` disables animations, transitions, smooth
  scrolling and heartbeat sweep while preserving focus and state colors.

## Layout

- Desktop: 240px fixed sidebar (brand, server switcher, grouped navigation:
  Operations / World / System, stronger resource panel), 56px topbar, 4px
  persistent server-condition strip under the topbar, content max-width 1440px
  with 24–32px gutters.
- Mobile `< 1024px`: sidebar becomes a `min(320px, 88vw)` slide-over with
  opaque overlay, 44px navigation rows, focus trap and body scroll lock.
- Topbar: breadcrumb/title left; live dot, command palette, locale and account
  menu right. Locale moves into the account menu on mobile; topbar stays clean.
- Global command palette (`Ctrl/Cmd+K` or `/`): 680px panel, 15px rows, blood
  active wash, keyboard navigation, focus trap, scroll lock.
- Modal/drawer/palette/mobile nav share a ref-counted body scroll lock; only the
  topmost dialog handles Escape and focus restoration.

## UX workflows

- **Login/Setup**: two-column identity + form. Left: blood marker, large hero
  with blood accent line, feature list and live health ribbon. Right: 480px
  operational card with blood rail, 28px heading, 15–16px controls, blood
  incident error band, rust submit button. Mobile stacks form first, identity
  below.
- **Dashboard**: operational header with condition rail, status pills, 4 key
  facts and lifecycle actions; four priority metric cards with semantic top
  rails; health checklist, activity feed with blood timeline, server cards,
  storage, recent backups and alerts with blood incident styling.
- **Console**: full-height terminal on desktop (`calc(100dvh - 14rem)`, min
  560px); mobile log viewport 44dvh (min 300px). Terminal chrome owns
  stream/pause/autoscroll/download/clear; filters wrap instead of hiding chips
  on desktop; blood error strip above logs with “show errors”; 15px mono
  command bar, rust prompt, 44px send, quick-command strip and attached status
  footer.
- **Players**: four summary cards (tracked, online, slots, RCON link), compact
  filter bar, 48px table rows / mobile action cards, labeled action menus with
  blood kick/ban hover, dossier drawer and consequence-aware ban modal.
- **Mods**: four summary cards; dedicated load-order panel with numbered rows,
  thumbnail, status badges, description, metadata, toggle, reorder pair and
  overflow menu; sticky quick-add card with Workshop ID input and Steam search;
  restart and metadata warnings use amber incident bands.
- **Config**: centered 1120px workspace (1080/1120 max width) with no second
  sidebar; tabs + search + advanced toggle share one toolbar row; categories
  are compact chips above the fields (single scrollable row on mobile, wrapped
  rows at XL); field rows use a balanced 330px label / flexible control grid
  with controls capped at 600px; inset list editor, blood validation and dirty
  markers; raw editor inset well with 14px mono, file tabs and line numbers;
  sticky save tray and route/unload guards.
- **Backups**: four state-railed summary cards + visible blood safety strip;
  desktop table with readable filenames/checksums and labeled overflow menu
  (restore blood-tinted); mobile cards with restore/danger styling; create,
  policy and restore modals use inset wells and a blood incident warning.
- **Server settings**: operational runtime strip + action buttons; section
  index chips (including blood danger link); inset network/RCON cards with 40px
  copy/reveal controls; inset automation blocks; blood-deep danger panel with
  typed confirmation; sticky save bar.
- **System**: four condition summary cards (panel, Docker, storage, Steam);
  Docker incident banner when unavailable; storage thresholds amber ≥80% /
  blood ≥90%; inset diagnostics, copyable operator commands; settings form with
  dirty guard; audit log with section marker, 13–14px rows, empty/error states.
- **Welcome / 404**: centered operational identity card with blood marker/hatch
  and one clear action.

## Rules

- Every destructive action confirms and states the consequence.
- Every async action shows pending → success/error (no silent clicks).
- No dead buttons. Missing Steam key/Docker shows why and how to fix.
- All API errors surface human-readable localized messages, not raw JSON.
- Keyboard: Ctrl/Cmd+K palette, `/` search, `g d/c/p/m/f/b/s/i` navigation.
- Accessibility: visible focus rings, focus traps, ARIA labels/live regions,
  `aria-activedescendant` palette, reduced-motion support.
- Responsive 360px → 4K; verified at 1440×900, 390×844 and 360×800 with zero
  horizontal overflow and zero console errors.
- Brand assets are code/SVG (raccoon mark), no raster dependency.
