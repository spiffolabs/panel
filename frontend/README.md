# Spiffo Panel — frontend

Vue 3.5 + Vite + TypeScript (strict) SPA for Project Zomboid server control.
The visual system follows [`../docs/DESIGN.md`](../docs/DESIGN.md); every request
and response type mirrors [`../docs/API.md`](../docs/API.md).

## Commands

```bash
npm install
npm run dev        # http://localhost:5173, proxies /api -> http://localhost:8080
npm run build      # vue-tsc -b + vite build -> dist/
npm run preview    # serve the production build locally
npm run typecheck  # vue-tsc only
```

Node 22 is required. Production hosting only needs the contents of `dist/` plus
an SPA fallback to `index.html` (DevOps owns the nginx/Docker side).

## Environment

| Variable | Default | Meaning |
| --- | --- | --- |
| `VITE_API_BASE` | `/api/v1` | API prefix. Keep `/api/v1` when using the proxy. |
| `VITE_MOCK` | unset | Dev-only fixture API + simulated SSE. Ignored in production builds. |

Copy `.env.example` to `.env` only if you need to override values. The Vite dev
server forwards `/api` to `http://localhost:8080`; no rewrite, matching the
backend contract.

## Mock mode (no backend required)

```bash
VITE_MOCK=1 npm run dev
```

- Open http://localhost:5173/login and sign in with **admin / spiffo-admin**.
- A realistic in-memory fixture world is seeded: *Riverside Requiem* and
  *Fort Redstone*, 12 players, three Workshop mods, logs, configs, backups,
  audit history, Docker/Steam diagnostics.
- Mutations and backups work end-to-end. Backup completion and activity arrive
  over simulated SSE; archives download a small placeholder blob.
- Fixture data resets on a full reload. The login token persists in
  `localStorage`.
- To preview the first-run wizard, run this in DevTools and reload:

```js
localStorage.setItem('spiffo:mock:force-setup', '1')
```

- To preview zero-server onboarding, use the welcome route with no fixture servers:

```js
localStorage.setItem('spiffo:mock:no-servers', '1')
```

Remove either key to return to the normal fixtures.

The mock is dynamically imported behind `import.meta.env.DEV && VITE_MOCK === '1'`,
so production bundles always use the real API.

## Routes

```
/login
/setup
/welcome                 (zero-server onboarding)
/servers/:id/dashboard
/servers/:id/console
/servers/:id/players
/servers/:id/mods
/servers/:id/config
/servers/:id/backups
/servers/:id/settings
/system
/* → themed 404
```

Selected server persists in `localStorage` and drives the sidebar switcher.
Keyboard: `Ctrl/Cmd+K` command palette, `g d` dashboard, `g c` console,
`g p` players, `g m` mods, `g b` backups, `g s` settings, `g i` system, `/`
focus the current page search.

## Structure

```
src/
  components/
    brand/        original inline Spiffo raccoon mark + wordmark
    ui/           Button, Panel, StatCard, DataTable, Modal, Drawer, Tabs,
                  Toast, ConfirmDialog, Sparkline, inputs, status pills, …
    layout/       shell, sidebar, topbar, server switcher
    command/      Ctrl/Cmd+K command palette
    config/       config field renderers + line-numbered code editor
  composables/    useEventStream (SSE, backoff, cleanup)
  lib/            fetch wrapper, formatters, session storage
  mocks/          dev fixture API, deterministic data, simulated SSE
  stores/         auth, servers, logs, dashboard, events, ui/toasts
  types/api.ts    typed mirror of docs/API.md
  views/          all screens
```

- Tokens are attached as `Authorization: Bearer …`; SSE passes `?token=`.
- A global 401 clears the session, stores and returns to `/login`.
- All API failures are converted to operator-readable copy before reaching a
  toast or banner — raw JSON is never surfaced.
- Design tokens live in `tailwind.config.ts` and CSS variables in `src/style.css`.
  Fonts are bundled (Space Grotesk, JetBrains Mono); no CDN or raster brand
  dependency. Workshop preview SVGs in `public/mock/` are demo fixtures only.

## QA screenshots

`scripts/qa-screenshots.mjs` and `scripts/qa-interactions.mjs` drive a local
mock-mode dev server with Playwright and write captures to `screenshots/`:

```bash
VITE_MOCK=1 npm run dev
npm install --no-save playwright
npx playwright install chromium
node scripts/qa-screenshots.mjs
node scripts/qa-interactions.mjs
```

Captured at 1440×900 and 390×844: login, dashboard, console, players,
configuration, backups, mods, system, player drawer, modals, command palette,
setup and 404.