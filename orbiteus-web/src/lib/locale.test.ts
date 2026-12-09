import { afterEach, describe, expect, it, vi } from "vitest";

import { canonicalLocale, persistLocaleAndReload, writeLocaleCookie } from "@/lib/locale";

describe("canonicalLocale", () => {
  it("accepts the four workplace codes and unknown → en", () => {
    expect(canonicalLocale("pl")).toBe("pl");
    expect(canonicalLocale("PL-pl")).toBe("pl");
    expect(canonicalLocale("de")).toBe("de");
    expect(canonicalLocale("xx")).toBe("en");
  });
});

describe("persistLocaleAndReload", () => {
  afterEach(() => {
    document.cookie = "orb_lang=; Path=/; Max-Age=0";
    document.documentElement.lang = "en";
  });

  it("reloads the document after persist when the locale changes", async () => {
    document.documentElement.lang = "en";
    writeLocaleCookie("en");
    const persist = vi.fn(async () => undefined);
    const reload = vi.fn();
    await persistLocaleAndReload("pl", persist, reload);
    expect(persist).toHaveBeenCalledWith("pl");
    expect(document.documentElement.lang).toBe("pl");
    expect(reload).toHaveBeenCalledOnce();
  });

  it("does not reload when the document is already that locale", async () => {
    document.documentElement.lang = "pl";
    writeLocaleCookie("pl");
    const persist = vi.fn(async () => undefined);
    const reload = vi.fn();
    await persistLocaleAndReload("pl", persist, reload);
    expect(persist).toHaveBeenCalledWith("pl");
    expect(reload).not.toHaveBeenCalled();
  });

  it("does not write or reload when persist fails", async () => {
    document.documentElement.lang = "en";
    writeLocaleCookie("en");
    const persist = vi.fn(async () => {
      throw new Error("no");
    });
    const reload = vi.fn();
    await expect(persistLocaleAndReload("pl", persist, reload)).rejects.toThrow("no");
    expect(document.documentElement.lang).toBe("en");
    expect(reload).not.toHaveBeenCalled();
  });
});
