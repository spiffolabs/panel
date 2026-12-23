# Spiffo Panel — Design System & UX brief

## Personality

A rugged survival control room built by people who actually run servers.
Quiet, tactile, high-signal. The interface takes its palette from Project
Zomboid: dark charcoal, desaturated olive and khaki, dried blood, and a
restrained rust accent. Never generic "bootstrap admin", never neon rainbow.
Spiffo is a raccoon: mischievous, resourceful, always rummaging through your
save files.

Voice: short, direct, functional. UI copy is localized in Russian (default) and
English; Russian is the primary product locale. No lorem ipsum.

## Palette (CSS variables, Tailwind theme)

The neutral base is cool graphite — deep enough to separate page, cards, inputs
and menus — while rust, dried blood, olive and khaki carry the Project Zomboid
identity as accents. Never return to a warm olive background where surfaces
blend together.

```
--pz-bg             #0f1414   page graphite / shell
--pz-surface        #171d1d   cards, panels, sidebar
--pz-surface-raised #202727   hover / nested / menus
--pz-surface-inset  #0b1010   inputs, terminal wells, editors
--pz-border         #34403f
--pz-border-strong  #52605d
--pz-text           #f2eee3
--pz-text-muted     #c1c8bf
--pz-text-faint     #9aa59d
--pz-olive          #879e58   selected/neutral accent
--pz-olive-hi       #a8c96f
--pz-rust           #d4673b   primary action / brand
--pz-rust-hi        #f08a56
--pz-success        #a8c96f   healthy / running
--pz-info           #8fc4c1   live / informational
--pz-warning        #e5b85d   warning / pending
--pz-blood          #b94b4b   dried blood: destructive / lethal / critical
--pz-blood-hi       #f27a76   hover, focus and readable danger text
--pz-danger         #b94b4b   semantic alias for blood
--pz-admin          #c7a27b   rare admin/mod indicator
--pz-overlay        rgba(5, 9, 9, 0.82)
--pz-focus          #f08a56
```

Compatibility aliases remain mapped in `frontend/src/style.css` and
`frontend/tailwind.config.ts`: `orange`/`rust` → rust, `lime`/`success` →
olive-green, `cyan`/`info` → muted blue-green, `amber`/`warning` → amber,
`red`/`blood`/`danger` → dried blood, `violet`/`admin` → khaki. Primary rust
buttons use dark ink `#101515`; danger buttons use `#fff4ee`. `text-faint` is
only for genuine metadata (timestamps, suffixes), never essential labels or
errors; hints and secondary copy use `text-muted`.

Semantic rules:

- Rust is the primary action and brand color.
- Blood is reserved for lethal/destructive consequences: delete, ban, kick,
  restore-risk, failed health, critical outage. It is never decoration, routine
  active navigation, or a competing CTA.
- Amber is warning/pending; olive-green is healthy; muted blue-green is info/live.
- Use `--pz-blood` for borders, dots, icons, fills and tinted backgrounds;
  use `--pz-blood-hi` for readable text and hover/focus.
- Boundaries and surface lightness carry hierarchy first; shadows are subtle
  depth only (`0 1px 2px rgba(0,0,0,.28)` cards, `0 16px 40px rgba(0,0,0,.42)`
  overlays). Never use permanent glow, decorative grid/noise, or glassmorphism.

Details: 1px borders, 4px control radius, 6px cards, 8px dialogs/drawers.
Monospace (`JetBrains Mono Variable`, Cyrillic-capable) for logs, IDs, ports,
config keys, command input; UI sans (`Inter Variable`, full Cyrillic) for all
copy and headings; `Space Grotesk Variable` only for the Latin brand wordmark.
All bundled via `@fontsource-variable/*` so the panel works offline.

Type scale: page title 24px/650/`-0.02em`, section 16px/650, card title
14px/600, body 14px/1.5, form labels 13px/500, secondary 12px, technical values
13px mono tabular-nums, eyebrow/table head 11px, log lines 12px/1.5, badges
11px. Never use type below 11px for readable content; do not apply `uppercase`
to localized Russian copy or excessive letter-spacing (>0.08em) to labels.

## Motion

Motion is functional and restrained: short, composited transforms/opacity only,
no parallax, background loops, bounce, or animation of live metric updates.
Tokens: `--motion-instant 100ms`, `--motion-fast 140ms`, `--motion-base 180ms`,
`--motion-panel 220ms`, `--motion-page 260ms`; easings `--ease-standard
cubic-bezier(0.2,0,0,1)`, `--ease-emphasized cubic-bezier(0.16,1,0.3,1)`,
`--ease-exit cubic-bezier(0.4,0,1,1)`.

- Page transition: opacity + `translateY(6px)` → 0 over 220ms, leave 100ms.
- Staggered reveal (`stagger-grid`): opacity + `translateY(6px)` over 180ms,
  24ms stagger capped at 160ms, only for short summary grids/cards on first load.
- Sidebar active indicator scales `scaleY(0→1)` over 150ms; active item uses
  olive tint `olive/15` and rust icon/bar.
- Mobile drawer/overlay: 220ms emphasized transform, overlay 160ms; modals and
  command palette 180ms slide/scale `.985→1`; dropdown/tooltip 100–140ms.
- Button hover 150ms, active `translateY(1px)` + slight brightness; toggles
  150ms; live status ring pulses once per 2.4s (max 2.2×, opacity ≤0.45);
  skeleton shimmer 1.8s; live console rows get a 600ms transient background
  arrival tint (`log-line-live`) without per-row transform.
- `prefers-reduced-motion: reduce` disables animations/transitions/smooth scroll
  while keeping focus and state colors.

## Layout

- Desktop: 216px fixed sidebar (logo, server switcher, flat navigation, compact
  resource meter + version), 56px topbar (breadcrumb, live dot, command palette,
  RU/EN switcher, account menu), content max-width 1440px with 16–32px gutters.
- Mobile `< 1024px`: sidebar becomes a focus-trapped slide-over with an opaque
  overlay; tables become cards or horizontally scrollable with sticky first
  column; touch targets are at least 40px.
- Global command palette (Ctrl/Cmd+K or `/`): navigate pages, start/stop/restart/
  save, create backup, switch server. Focus-trapped with body scroll lock.
- Dropdowns, tooltips and popovers are teleported to `body`, measured after
  mount, flipped to the side with available space, clamped to an 8px viewport
  margin, scrollable internally, and repositioned on resize/scroll/visual
  viewport changes. The sidebar server switcher opens start-aligned and never
  clips long server names off-screen.
- Toasts bottom-right; destructive actions confirm and state the consequence.
  Server deletion requires typing the server name.
- Consistent loading skeletons and empty states with a one-line action.

## Information hierarchy

- Every screen has one title, an optional one-line context sentence and one
  primary action. Marketing hero blocks, eyebrow labels and repeated explainers
  are removed; stable explanations live in contextual `Tooltip`/`InfoHint`.
- All displayed strings go through `vue-i18n` (`frontend/src/i18n/en.ts` and
  `ru.ts`). Russian is the default locale (`spiffo.locale` in localStorage);
  English is a first-class fallback. Backend/raw content (logs, mod names, config
  keys) stays untranslated; known backend error codes and health messages are
  localized in the frontend.
- Tooltip contract: teleported fixed bubble, 400ms hover delay, immediate on
  keyboard focus, click-toggle on touch, Escape/outside click closes, 8px
  viewport clamp and flip, `aria-describedby` only while open. Essential
  instructions/errors are never tooltip-only.

## Core visual components

`InfoHint` (icon button + tooltip), `StatCard` (label, value, delta/sparkline,
icon, tone), `StatusPill` (dot + label, pulsing when live), `DataTable`,
`Drawer` (player detail), `ConfirmDialog`, `ConfigField` (toggle, slider+number,
select, text, list; field help moved into an info hint), `BackupRow`, `ModCard`,
`CommandInput` (inline RCON suggestions + persistent history), `Sparkline`
(inline SVG), `EmptyState`.

Log level colors: DEBUG=faint, INFO=muted blue-green/olive, WARN=amber,
ERROR=blood, CHAT=olive, ADMIN=khaki, SYSTEM=muted. Row tint only for WARN/ERROR.

## Inline suggestions

The RCON command input (`CommandInput.vue` + `lib/commandSuggestions.ts`) keeps
the editable input as the source of truth:

- Ghost completion overlay (non-interactive, `aria-hidden`) for the single best
  candidate and a compact listbox when multiple candidates match.
- Data-driven catalog of common Project Zomboid dedicated-server commands and
  documented argument values; unknown/free-form commands and arguments always
  remain sendable unchanged. No invented values.
- `Tab` or `Right Arrow` at end of input accepts; `ArrowUp/Down` navigate the
  open list (otherwise command history); `Enter` sends unless a candidate is
  explicitly highlighted; `Escape` dismisses without clearing.
- Disabled during IME composition/non-collapsed selection; 150ms debounce;
  ARIA combobox/listbox with active descendant and live announcements; tappable
  rows on touch.
- Command history persists per server in localStorage (max 60 entries).

## Screens

1. **Setup** — compact centered first-run form (panel name, admin username,
   strong password with inline requirements, confirm), runtime detected on the
   server; one-shot security hint. **Login** — centered logo + username/password
   + submit, error/cooldown, API status line and RU/EN switcher. No marketing.
2. **Dashboard** — compact status summary (server state/health badges, uptime,
   survivors, RCON, world save) with lifecycle quick controls (start/stop/
   restart/save), 4 stat cards (players, CPU, memory, backups), health checklist,
   live activity feed (SSE), storage meter, recent backups, alerts, server cards.
3. **Console** — terminal-first: dominant log stream, compact icon toolbar
   (level/source/search/pause/autoscroll/clear/download), command input with
   inline suggestions, `↑/↓` persistent history and quick-command chips, live
   connection status.
4. **Players** — title, search/online filter/sort, broadcast, table with avatars
   and access badges, row actions (kick/ban/unban/whitelist), detail drawer,
   ban modal, broadcast composer.
5. **Mods** — title, add mods, restart-required banner, Steam-offline guidance,
   summary strip, workshop cards with previews, enable/disable, reorder, remove,
   add-by-ID and Steam search modal.
6. **Configuration** — category sidebar, search, advanced toggle, friendly fields
   with help in info tooltips, raw INI/Lua editor tab, validation, sticky
   "unsaved changes" bar with Save / Save & restart.
7. **Backups** — summary strip, create (save-first toggle, compression),
   progress state, table with size/age/checksum, download, restore with
   safety-backup confirm, delete, policy modal.
8. **Server settings** — identity/ports/RCON (masked, copy, fixed-port note in
   tooltip), Docker image, CPU/RAM/disk limits, auto-backup and auto-restart
   schedules, danger zone.
9. **System** — runtime summary strip (panel, Docker, storage, Steam), Docker
   diagnostics, storage, Steam key, copyable operator notes, panel settings,
   deployment facts, audit log table.
10. **Welcome** — empty-server state with one sentence and Create server /
    System actions. **404** — minimal "blocked road" with return links.

## Rules

- Every destructive action confirms and states the consequence.
- Every async action shows pending → success/error (no silent clicks).
- No dead buttons. If a feature needs Steam key/Docker, show why and how to fix.
- All API errors surface human-readable localized messages, not raw JSON.
- Keyboard: Ctrl/Cmd+K palette, `/` focus search, `g d` dashboard, `g c` console.
- Accessibility: visible focus rings, focus traps in sidebar/modals/drawers/
  palette, aria labels, live announcements, prefers-reduced-motion respected.
- Responsive 360px → 4K. Test at 1440×900, 1024×768, 768×1024, 390×844, 360×800.
- Brand assets are code/SVG (raccoon mark), no raster dependency.
