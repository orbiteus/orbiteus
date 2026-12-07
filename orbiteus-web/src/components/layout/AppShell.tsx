import { useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Link, Navigate, Outlet, useLocation, useNavigate } from "react-router";

import { Sidebar } from "@/components/layout/Sidebar";
import { CommandPalette } from "@/features/command/CommandPalette";
import { Button } from "@/components/ui/button";
import { logoutRequest, useMe } from "@/lib/auth";
import { apiFetch } from "@/lib/http";
import { applyBranding, useBranding } from "@/lib/branding";
import i18n from "i18next";
import { useEffect } from "react";

export function AppShell() {
  const me = useMe();
  const branding = useBranding();
  const loc = useLocation();
  const nav = useNavigate();
  const qc = useQueryClient();
  const { t } = useTranslation();

  useEffect(() => {
    if (branding.data) applyBranding(branding.data);
  }, [branding.data]);

  useEffect(() => {
    if (me.data?.language && me.data.language !== i18n.language) {
      void i18n.changeLanguage(me.data.language);
    }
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
    await i18n.changeLanguage(lang);
    await apiFetch("/api/v2/auth/me", {
      method: "PATCH",
      body: JSON.stringify({ language: lang }),
    });
    await qc.invalidateQueries({ queryKey: ["auth", "me"] });
  }

  return (
    <div className="flex min-h-screen">
      <CommandPalette />
      <Sidebar />
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex items-center justify-end gap-3 border-b border-zinc-200 px-4 py-2">
          <Button variant="ghost" size="sm" onClick={() => void onLang("en")}>
            EN
          </Button>
          <Button variant="ghost" size="sm" onClick={() => void onLang("pl")}>
            PL
          </Button>
          <Link to="/settings/security" className="text-sm hover:underline">
            {t("shell.security")}
          </Link>
          <span className="text-sm text-zinc-600">{me.data.email}</span>
          <Button variant="outline" size="sm" onClick={() => void onLogout()}>
            {t("shell.logout")}
          </Button>
        </header>
        <main className="flex-1 p-6">
          <Outlet />
        </main>
      </div>
    </div>
  );
}
