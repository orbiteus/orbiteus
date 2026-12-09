import { readCookie } from "@/lib/api";

const MUTATING = new Set(["POST", "PUT", "PATCH", "DELETE"]);

/** Cookie session fetch with CSRF on mutations. */
export async function apiFetch(input: string, init: RequestInit = {}): Promise<Response> {
  const headers = new Headers(init.headers);
  const method = (init.method ?? "GET").toUpperCase();
  if (MUTATING.has(method)) {
    headers.set("X-CSRF-Token", readCookie("orb_csrf") ?? "");
  }
  if (init.body && !(init.body instanceof FormData) && !headers.has("content-type")) {
    headers.set("content-type", "application/json");
  }
  return fetch(input, { ...init, credentials: "include", headers });
}
