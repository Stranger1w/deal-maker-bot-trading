# AI_RULES.md — Deal Maker

Rules for anyone (human or AI) editing this codebase. This file supersedes generic defaults.

## Tech stack

- **React 19 + TypeScript (strict)** — all UI and logic; path alias `@/*` → `src/*`.
- **TanStack Start** (`@tanstack/react-start`) — full-stack framework: SSR, server functions, CSRF + auth middleware. Entries: `src/start.ts`, `src/server.ts`.
- **TanStack Router** — file-based routing in `src/routes/`; `routeTree.gen.ts` is generated, never hand-edit it.
- **TanStack Query** — server state; shared `queryOptions` live in `src/lib/queries.ts`.
- **Vite 8** + `@lovable.dev/vite-tanstack-config` — dev/build; do not re-add the plugins it already includes.
- **Tailwind CSS v4 + shadcn/ui** (new-york style) — design tokens in `src/styles.css`; primitives in `src/components/ui/`.
- **Supabase** (`@supabase/supabase-js`) — database, auth, RLS; migrations in `supabase/migrations/`.
- **Nitro** — deploy target: Cloudflare Workers preset (web) or `node-server` preset (Electron desktop / Railway); cron via `POST /api/public/*`.
- **Bun** — package manager, test runner (`bun test src`), scripts.
- **Supporting libs** — zod (validation), react-hook-form (forms), recharts (charts), lucide-react (icons), sonner (toasts), date-fns (date math).

## Library rules — what to use for what

| Need | Use | Never |
| --- | --- | --- |
| Routing | TanStack Router (`createFileRoute`) | react-router, hand-editing `routeTree.gen.ts` |
| Styling | Tailwind v4 + semantic tokens (`bg-card`, `text-success`, …) composed with `cn()` from `@/lib/utils` | Hardcoded hex/rgb colors, inline styles |
| UI primitives | shadcn/ui from `src/components/ui/` (import only) | Editing files under `src/components/ui/` |
| Icons | lucide-react | Any other icon set |
| Charts | recharts | Hand-rolled canvas/svg charts |
| Forms | react-hook-form + zod + @hookform/resolvers | Ad-hoc uncontrolled state |
| Toasts | sonner (`Toaster` already mounted in `__root.tsx`) | `alert()`, custom toast code |
| Server data | TanStack Query (`queryOptions` in `src/lib/queries.ts`) | Ad-hoc `fetch` inside components |
| Mutations / server logic | `createServerFn` in `src/lib/*.functions.ts` with zod input and `.middleware([requireSupabaseAuth])` | Calling Supabase admin from the browser |
| Server-only code | `src/lib/*.server.ts`, dynamic-imported inside handlers | Importing `.server.ts` from client modules |
| Database | Supabase clients from `@/integrations/supabase/*` | Raw SQL outside `supabase/migrations/` |
| Dates / numbers | `src/lib/format.ts` helpers (`money`, `pct`, `dateTime`, `uptime`), es-ES locale | Scattered `toLocaleString` calls |
| Tests | bun test, co-located `*.test.ts` | — |

## Conventions

- **Language:** UI copy and code comments are Spanish; identifiers too (`informeCarry`, `senalDe`).
- **File suffixes carry meaning:** `.functions.ts` = server functions, `.server.ts` = server-only, `.test.ts` = test, plain `.ts` = pure/shared.
- **Pure domain logic:** indicators (`src/lib/indicators/`), strategies (`src/lib/strategies/`), and the backtest engine (`src/lib/backtest/`) stay I/O-free and deterministic.
- **Env:** client reads `VITE_SUPABASE_URL` / `VITE_SUPABASE_PUBLISHABLE_KEY`; server secrets via `process.env` (wrangler `secret put`), never committed.
- **Dependencies:** do not add npm packages without asking.
- **Git:** never rewrite published history (Lovable sync); keep the branch working.
