import createClient, { type Middleware } from "openapi-fetch";

import type { paths } from "@/shared/api/schema";

const MUTATING = new Set(["POST", "PUT", "PATCH", "DELETE"]);

export function readCookie(name: string): string | undefined {
  if (typeof document === "undefined") return undefined;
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
    if (response.status !== 401 || request.url.includes("/api/v2/auth/")) {
      return response;
    }
    if (!(await refreshSession())) {
      if (typeof window !== "undefined") {
        window.location.assign(`/login?next=${encodeURIComponent(location.pathname)}`);
      }
      return response;
    }
    return request.method === "GET" ? fetch(request) : response;
  },
};

function baseUrl(): string {
  if (typeof window !== "undefined" && window.location?.origin) {
    return window.location.origin;
  }
  return "http://127.0.0.1";
}

export const api = createClient<paths>({ baseUrl: baseUrl(), credentials: "include" });
api.use(csrf, sessionRefresh);
