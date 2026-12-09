import { useQueryClient } from "@tanstack/react-query";
import { Search, Sparkles, UserRound } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, Navigate, Outlet, useLocation, useNavigate } from "react-router";

import { Breadcrumbs } from "@/components/layout/Breadcrumbs";
import { Sidebar } from "@/components/layout/Sidebar";
import { CommandPalette, openCommandPalette } from "@/features/command/CommandPalette";
import { Button } from "@/components/ui/button";
import { logoutRequest, useMe } from "@/lib/auth";
import { applyBranding, useBranding } from "@/lib/branding";
import {
  canonicalLocale,
  persistLocaleAndReload,
  readLocaleCookie,
  writeLocaleCookie,
} from "@/lib/locale";
import { useWorkplaceRealtime } from "@/lib/realtime";

export function AppShell() {
  const me = useMe();
  const branding = useBranding();
  const loc = useLocation();
  const nav = useNavigate();
  const qc = useQueryClient();
  const { t } = useTranslation();
  const [menu, setMenu] = useState(false);
  useWorkplaceRealtime(Boolean(me.data));

  useEffect(() => {
    if (branding.data) applyBranding(branding.data);
  }, [branding.data]);

  useEffect(() => {
    if (!me.data?.language) {
      return;
    }
    const fromMe = canonicalLocale(me.data.language);
    if (readLocaleCookie() === fromMe) {
      return;
    }
    writeLocaleCookie(fromMe);
    if (canonicalLocale(document.documentElement.lang) === fromMe) {
      return;
    }
    window.location.reload();
  }, [me.data?.language]);

  if (me.isLoading) {
    return <p className="p-8 text-sm text-zinc-500">{t("loading")}</p>;
  }
  if (!me.data) {
    return (
      <Navigate
        to={`/login?next=${encodeURIComponent(`${loc.pathname}${loc.search}`)}`}
        replace
      />
    );
  }

  async function onLogout() {
    await logoutRequest();
    qc.clear();
    nav("/login");
  }

  async function onLang(lang: string) {
    setMenu(false);
    await persistLocaleAndReload(lang);
  }

  return (
    <div className="flex min-h-screen bg-zinc-50">
      <CommandPalette />
      <Sidebar />
      <div className="flex min-w-0 flex-1 flex-col bg-white">
        <header className="flex h-[52px] items-center justify-between gap-3 border-b border-zinc-200 px-4">
          <Breadcrumbs />
          <div className="flex items-center gap-1.5">
            <Button type="button" variant="outline" size="sm" onClick={() => openCommandPalette()}>
              <Search className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">{t("shell.search")}</span>
              <kbd className="hidden rounded border border-zinc-200 bg-zinc-50 px-1 font-mono text-[10px] text-zinc-500 sm:inline">
                ⌘K
              </kbd>
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              aria-label={t("nav.agentConsole")}
              onClick={() => nav("/assistant")}
            >
              <Sparkles className="h-4 w-4" />
            </Button>
            <div className="relative">
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label={me.data.email}
                onClick={() => setMenu((v) => !v)}
              >
                <UserRound className="h-4 w-4" />
              </Button>
              {menu ? (
                <div className="absolute right-0 z-20 mt-1 w-56 rounded-lg border border-zinc-200 bg-white py-1 shadow-lg">
                  <p className="truncate px-3 py-2 text-xs text-zinc-500">{me.data.email}</p>
                  <Link
                    to="/settings/security"
                    className="block px-3 py-1.5 text-sm hover:bg-zinc-50"
                    onClick={() => setMenu(false)}
                  >
                    {t("shell.security")}
                  </Link>
                  <button
                    type="button"
                    className="block w-full px-3 py-1.5 text-left text-sm hover:bg-zinc-50"
                    onClick={() => void onLang("en")}
                  >
                    English
                  </button>
                  <button
                    type="button"
                    className="block w-full px-3 py-1.5 text-left text-sm hover:bg-zinc-50"
                    onClick={() => void onLang("pl")}
                  >
                    Polski
                  </button>
                  <button
                    type="button"
                    className="block w-full px-3 py-1.5 text-left text-sm text-red-600 hover:bg-zinc-50"
                    onClick={() => void onLogout()}
                  >
                    {t("shell.logout")}
                  </button>
                </div>
              ) : null}
            </div>
          </div>
        </header>
        <main className="flex-1 overflow-auto p-6">
          <div className="mx-auto max-w-6xl">
            <Outlet />
          </div>
        </main>
      </div>
    </div>
  );
}
