import { readCookie } from "@/lib/api";
import { apiFetch } from "@/lib/http";

export const LOCALE_COOKIE = "orb_lang";
export const UI_LOCALES = ["en", "pl", "de", "fr"] as const;
export type UiLocale = (typeof UI_LOCALES)[number];

export function canonicalLocale(raw: string | undefined | null): UiLocale {
  const two = (raw ?? "en").trim().toLowerCase().slice(0, 2);
  for (const code of UI_LOCALES) {
    if (two === code) {
      return code;
    }
  }
  return "en";
}

export function readLocaleCookie(): UiLocale | null {
  const raw = readCookie(LOCALE_COOKIE);
  if (!raw) {
    return null;
  }
  return canonicalLocale(decodeURIComponent(raw));
}

export function writeLocaleCookie(lang: UiLocale): void {
  document.cookie = `${LOCALE_COOKIE}=${lang}; Path=/; Max-Age=31536000; SameSite=Lax`;
}

export function applyDocumentLocale(lang: UiLocale): void {
  document.documentElement.lang = lang;
}

/** First paint: cookie (set by the previous document) wins over the HTML default. */
export function bootstrapLocale(): UiLocale {
  const lang = readLocaleCookie() ?? "en";
  applyDocumentLocale(lang);
  return lang;
}

export async function persistAccountLocale(code: UiLocale): Promise<void> {
  const res = await apiFetch("/api/v2/auth/me", {
    method: "PATCH",
    body: JSON.stringify({ language: code }),
  });
  if (!res.ok) {
    throw new Error(`locale persist failed: ${res.status}`);
  }
}

/**
 * Persist, then reload the document. UI locale is a document property
 * (`<html lang>` + dictionaries on boot), not a live React patch.
 */
export async function persistLocaleAndReload(
  lang: string,
  persist: (code: UiLocale) => Promise<void> = persistAccountLocale,
  reload: () => void = () => {
    window.location.reload();
  },
): Promise<void> {
  const code = canonicalLocale(lang);
  const current = readLocaleCookie() ?? canonicalLocale(document.documentElement.lang);
  const already = current === code && canonicalLocale(document.documentElement.lang) === code;
  await persist(code);
  writeLocaleCookie(code);
  applyDocumentLocale(code);
  if (already) {
    return;
  }
  reload();
}
