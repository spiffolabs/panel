# Spiffo Panel — Design System & UX brief

## Personality

A rugged survival control room built by people who actually run servers.
Dark, tactile, high-signal. Hazard orange for action, acid lime for healthy,
cyan for live data. Never generic "bootstrap admin". Spiffo is a raccoon:
mischievous, resourceful, always rummaging through your save files.

Tagline: **"Your server. Your rules. No surprises."**
Voice: short, direct, slightly playful. English UI (MVP), no lorem ipsum.

## Palette (CSS variables, Tailwind theme)

```
--bg           #080c0a   near-black green
--bg-elev      #0e1411   app background
--panel        #121a16   cards
--panel-2      #17221c   hover / nested
--border       #24322a
--border-hi    #35473c
--text         #e9f0ea
--muted        #93a398
--faint        #5f7166
--orange       #ff6b2c   primary action / brand
--orange-hi    #ff8a54
--lime         #b8f34a   healthy / success
--cyan         #5ad7e8   info / live
--amber        #ffc247   warning
--red          #ff5062   danger
--violet       #b58cff   admin / mod
```

Subtle details: 1px borders, faint grid/noise background, 4–6px radii (not
pill-heavy), orange glow only on primary CTA and live indicators. Monospace
(`JetBrains Mono`) for logs, IDs, ports, config keys. Sans (`Space Grotesk`) for
UI. Both bundled via `@fontsource-variable/*` so the panel works offline.

## Layout

- Desktop: 232px fixed sidebar (logo, server switcher, nav, resource mini-meter,
  version), 56px topbar (breadcrumb, live status, Ctrl+K, avatar menu), content
  max-width 1440px with 24–32px gutters.
- Mobile < 900px: sidebar becomes slide-over, bottom-safe action bars, tables
  become cards or horizontally scrollable with sticky first column.
- Global command palette (Ctrl/Cmd+K): navigate pages, start/stop/restart/save,
  create backup, switch server, open docs.
- Toasts bottom-right; destructive actions always use a typed confirmation modal
  (e.g. type server name to delete, simple confirm for restart).
- Consistent loading skeletons and empty states with a one-line action.

## Core visual components

`StatCard` (label, value, delta/sparkline, icon, tone), `StatusPill` (dot + label,
pulsing when live), `ServerCard`, `HealthList`, `LogConsole` (virtualized enough
for 2k lines, colored levels, search highlight, pause/auto-scroll), `DataTable`,
`Drawer` (player detail), `ConfirmDialog`, `ConfigField` (toggle, slider+number,
select, text, list), `BackupRow`, `ModCard`, `Sparkline` (inline SVG), `EmptyState`.

Log level colors: DEBUG=faint, INFO=cyan/green, WARN=amber, ERROR=red,
CHAT=lime, ADMIN=violet, SYSTEM=muted. Row tint only for WARN/ERROR, no rainbow.

## Screens (MVP)

1. **Setup** — first-run wizard: panel name, admin username, strong password,
   runtime summary (detected), "Create panel". Login — split screen with ASCII/ SVG
   Spiffo, status ribbon, no marketing fluff.
2. **Dashboard** — "all systems" hero with server status and quick actions,
   4 stat cards (players online, CPU, memory, backups), health checklist, live
   activity feed (SSE), storage meter, recent backups, alerts.
3. **Console** — terminal-first: big colored log stream, filters (level, source),
   search, pause/autoscroll, download, command input with `↑/↓` history and
   quick-command chips. Connection state visible.
4. **Players** — searchable table, online filter, avatars/initials, access badges,
   row actions (kick/ban/unban/whitelist), detail drawer, broadcast composer.
5. **Mods** — workshop cards with Steam previews, add-by-ID and search (if key),
   enable/disable, reorder, restart-required banner, sync state.
6. **Configuration** — category sidebar, search, friendly fields with help text,
   advanced toggle, raw INI/Lua editor tab, validation, sticky "unsaved changes"
   bar with Save / Save & restart.
7. **Backups** — retention summary + storage bar, create (save-first toggle,
   compression), progress state, table with size/age/checksum, download, restore
   with safety-backup confirm, delete.
8. **Server settings** — identity/ports/RCON (masked, copy), Docker image,
   CPU/RAM/disk limits, auto-backup and auto-restart schedules, danger zone.
9. **System** — Docker connection, DinD limits, host disk, Steam API key, audit
   log table, panel version/updates, docs links.
10. **404** — "This road is blocked" with return home.

## Rules

- Every destructive action confirms and states the consequence.
- Every async action shows pending → success/error (no silent clicks).
- No dead buttons. If a feature needs Steam key/Docker, show why and how to fix.
- All API errors surface human-readable messages, not raw JSON.
- Keyboard: Ctrl/Cmd+K palette, `/` focus search, `g d` dashboard, `g c` console.
- Accessibility: visible focus rings, aria labels, prefers-reduced-motion respected.
- Responsive 360px → 4K. Test at 1440×900, 1024×768, 390×844.
- Brand assets are code/SVG (raccoon mark), no raster dependency.