# 28 — Frontend conventions (`orbiteus-web`)

## Folder structure

CalTraining layout: Vite + `src/app/App.tsx` routes. **Never** loop
model/TOML fields into inputs ([ADR-0035](./adr/0035-caltrain-frontend-not-mantine.md)).

```
orbiteus-web/
  package.json
  pnpm-lock.yaml
  vite.config.ts
  tsconfig.json
  components.json              # shadcn config
  index.html
  src/
    main.tsx
    app/
      App.tsx                  # THE route table (CalTraining)
      layout/
        nav.ts
    styles.css                 # @import "tailwindcss"; theme tokens
    lib/
      api.ts                   # openapi-fetch client + middlewares
      auth.ts                  # useMe, requireAuth loader, logout
      query.ts                 # QueryClient factory
      realtime.ts              # workplace EventSource → query invalidation
      i18n.ts                  # i18next init from orb_lang cookie
      locale.ts                # cookie + html lang + persist then reload
      utils.ts                 # cn()
      problem.ts               # parse problem+json → ApiProblem
    shared/api/schema.ts       # GENERATED from /api/v2/openapi.json — do not edit
    components/
      ui/                      # shadcn generated components
      layout/
        AppShell.tsx
        Sidebar.tsx
        nav.ts                 # hand-written navigation array
      common/                  # DataTable, ConfirmDialog, EmptyState, ErrorState
    features/
      auth/                    # LoginPage, TotpStep, api.ts
      admin/                   # users, tokens, connectors, audit, system
      <feature>/
        api.ts                 # query/mutation hooks for this feature
        <Name>Page.tsx         # one feature page, not a field-loop form
        components/
    locales/
      en/common.json
      pl/common.json
  tests/e2e/                   # Playwright
```

## Adding a screen (the only way)

If the user asked for a kanban / pipeline / calendar / detail, **that** is
the page. Do not emit a Mantine (or shadcn) form of every SeaORM column.

1. Create `src/features/<feature>/<Name>Page.tsx` (CalTraining).
2. Hooks in `src/features/<feature>/api.ts` (`openapi-fetch` + Query).
3. Register the route in `src/app/App.tsx`.
4. Optional nav entry.
5. Strings in `src/locales/en/<ns>.json`.
6. Vitest for logic; Playwright for critical flows.

Nothing is discovered at runtime from modules.

## `vite.config.ts`

```ts
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import path from "node:path";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "@": path.resolve(__dirname, "src") } },
  server: {
    port: 5173,
    proxy: {
      "/api": "http://127.0.0.1:8080",
      "/mcp": "http://127.0.0.1:8080",
      "/health": "http://127.0.0.1:8080",
    },
  },
});
```

## API client — `src/lib/api.ts`

```ts
import createClient, { type Middleware } from "openapi-fetch";
import type { paths } from "@/shared/api/schema";

const MUTATING = new Set(["POST", "PUT", "PATCH", "DELETE"]);

function readCookie(name: string): string | undefined {
  return document.cookie
    .split("; ")
    .find((c) => c.startsWith(`${name}=`))
    ?.slice(name.length + 1);
}

const csrf: Middleware = {
  onRequest({ request }) {
    if (MUTATING.has(request.method)) {
      request.headers.set("X-CSRF-Token", readCookie("orb_csrf") ?? "");
    }
    return request;
  },
};

let refreshing: Promise<boolean> | null = null;

async function refreshSession(): Promise<boolean> {
  refreshing ??= fetch("/api/v2/auth/refresh", {
    method: "POST",
    credentials: "include",
    headers: { "X-CSRF-Token": readCookie("orb_csrf") ?? "" },
  })
    .then((r) => r.ok)
    .finally(() => {
      refreshing = null;
    });
  return refreshing;
}

const sessionRefresh: Middleware = {
  async onResponse({ request, response }) {
    if (response.status !== 401 || request.url.includes("/api/v2/auth/")) return response;
    if (!(await refreshSession())) {
      window.location.assign(`/login?next=${encodeURIComponent(location.pathname)}`);
      return response;
    }
    // Only GET is replayed: a mutation body may already be consumed.
    return request.method === "GET" ? fetch(request) : response;
  },
};

export const api = createClient<paths>({ baseUrl: "/", credentials: "include" });
api.use(csrf, sessionRefresh);
```

A mutation that hits 401 surfaces the error; the caller retries after the
session was refreshed.

## Query keys and hooks — pattern

```ts
// src/features/admin/companiesApi.ts
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

export const companyKeys = {
  list: (params: Record<string, string>) => ["base", "company", "list", params] as const,
};

export function useCompanies(params: Record<string, string>) {
  return useQuery({
    queryKey: companyKeys.list(params),
    queryFn: async () => {
      const r = await apiFetch("/api/v2/objects/base/company");
      if (!r.ok) throw new Error("load failed");
      return asItems(await r.json());
    },
    placeholderData: keepPreviousData,
    staleTime: 30_000,
  });
}
```

Rules: keys start with `[module, object, …]`; invalidate by prefix; never
`fetch` inside `useEffect`; `staleTime` 30 s default (set in `query.ts`).

## Routes — `src/app/App.tsx`

CalTraining: `<Routes>` / `<Route>` (React Router). This list must match
[06-frontend.md](./06-frontend.md). Example: `/login`, `/`, `/admin/companies`,
`/admin/*`, `/portal`.
Admin routes are hidden in `nav.ts` and guarded in the page (redirect to
`/` with a toast) unless `me.is_superadmin` or `me.roles` contains
`kernel.admin`; the server enforces it anyway.

Login page: call `GET /api/v2/auth/oidc/config`; when `enabled`, show a
button that navigates (full page) to `/api/v2/auth/oidc/start?next=<next>`.
Show `?error=<code>` from the callback as a translated message.

Edit forms send `If-Match` with the record's `ETag`; on `412` show
"This record was changed by someone else" and offer reload.

## Auth helpers — `src/lib/auth.ts`

- `fetchMe()` ⇒ `GET /api/v2/auth/me`; 401 ⇒ `null`.
- `requireAuth` loader: `me = await queryClient.ensureQueryData(meQuery)`;
  `null` ⇒ `redirect("/login?next=…")`.
- `useMe()` hook reads the same query.
- Logout: `POST /api/v2/auth/logout`, `queryClient.clear()`, navigate `/login`.

## UI rules

- **White-label:** `document.title`, favicon, login heading, sidebar mark
  from `GET /api/v2/branding`. Do not hardcode `Orbiteus`
  ([40](./40-white-label.md)).
- shadcn components only (`pnpm dlx shadcn@latest add button table dialog …`).
  Customize via `styles.css` theme variables, not by forking components.
- Icons: `lucide-react`. Toasts: `sonner`. Tables: shadcn `table` +
  `@tanstack/react-table` (listed in [03-stack-and-versions.md](./03-stack-and-versions.md)).
- Forms: react-hook-form + `zodResolver`. Map `422` problem `errors` to
  `setError(field, …)`.
- Confirmation: `409 action.confirmation_required` ⇒ `ConfirmDialog` with
  `summary`; on confirm resend with `confirm_token`.
- Every page handles loading (skeleton), empty, and error states.
- Dates: `Intl.DateTimeFormat` with the user's `timezone` from `me`.

## Codegen

```bash
pnpm --dir orbiteus-web gen:api
# = openapi-typescript http://localhost:8080/api/v2/openapi.json -o src/shared/api/schema.ts
```

CI fails if `schema.ts` differs from a fresh generation against the test
kernel.
