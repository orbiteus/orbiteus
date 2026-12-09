import { Boxes, Building2, Sparkles, Users, type LucideIcon } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate } from "react-router";

import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";

const TILES: { key: "companies" | "users" | "modules" | "myAgents"; href: string; icon: LucideIcon }[] = [
  { key: "companies", href: "/admin/companies", icon: Building2 },
  { key: "users", href: "/admin/users", icon: Users },
  { key: "modules", href: "/admin/modules", icon: Boxes },
  { key: "myAgents", href: "/agents", icon: Sparkles },
];

export function DashboardPage() {
  const { t } = useTranslation();
  const nav = useNavigate();
  const [ask, setAsk] = useState("");

  return (
    <div className="space-y-8">
      <div>
        <h1 className="text-xl font-semibold tracking-tight">{t("nav.dashboard")}</h1>
        <p className="mt-1 text-sm text-zinc-500">
          {t("dash.engineReadyPrefix")}{" "}
          <Link to="/admin/modules" className="text-zinc-900 underline">
            {t("dash.modules")}
          </Link>{" "}
          {t("dash.engineReadySuffix")}
        </p>
      </div>
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        {TILES.map((tile) => (
          <Link key={tile.key} to={tile.href} className="block">
            <Card className="flex items-start justify-between transition-colors hover:bg-zinc-50">
              <div>
                <h2 className="text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                  {t(`dash.${tile.key}`)}
                </h2>
                <p className="mt-1 text-sm text-zinc-700">{t("dash.open")}</p>
              </div>
              <span className="rounded-md bg-zinc-100 p-2.5 text-zinc-800">
                <tile.icon className="h-6 w-6" />
              </span>
            </Card>
          </Link>
        ))}
      </div>
      <Card>
        <p className="mb-3 flex items-center gap-2 text-sm font-semibold">
          <Sparkles className="h-4 w-4" />
          {t("dash.aiStrip")}
        </p>
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            const q = ask.trim();
            if (!q) {
              nav("/assistant");
              return;
            }
            nav(`/assistant?q=${encodeURIComponent(q)}`);
          }}
        >
          <Input
            value={ask}
            onChange={(e) => setAsk(e.target.value)}
            placeholder={t("dash.askPlaceholder")}
          />
          <Button type="submit">{t("dash.ask")}</Button>
        </form>
      </Card>
      <section>
        <h2 className="mb-2 text-sm font-semibold">{t("dash.quick")}</h2>
        <div className="flex flex-wrap gap-2">
          {TILES.map((tile) => (
            <Button key={tile.key} variant="outline" size="sm" asChild>
              <Link to={tile.href}>{t(`dash.${tile.key}`)}</Link>
            </Button>
          ))}
        </div>
      </section>
    </div>
  );
}
