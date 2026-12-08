import { useQuery } from "@tanstack/react-query";
import { Boxes, Building2, Handshake, Sparkles, Users } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate } from "react-router";

import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

const TILES = [
  { key: "companies" as const, href: "/admin/companies", icon: Building2, tint: "bg-sky-50 text-sky-700", qk: ["base", "company", "list"] as const, path: "/api/v2/objects/base/company" },
  { key: "partners" as const, href: "/admin/partners", icon: Handshake, tint: "bg-violet-50 text-violet-700", qk: ["base", "partner", "list"] as const, path: "/api/v2/objects/base/partner" },
  { key: "users" as const, href: "/admin/users", icon: Users, tint: "bg-cyan-50 text-cyan-700", qk: ["kernel", "user", "list"] as const, path: "/api/v2/admin/users" },
  { key: "modules" as const, href: "/admin/modules", icon: Boxes, tint: "bg-zinc-100 text-zinc-700", qk: ["admin", "modules"] as const, path: "/api/v2/admin/modules" },
];

function useCount(path: string, key: readonly string[]) {
  return useQuery({
    queryKey: ["dash", "count", ...key],
    queryFn: async () => {
      const r = await apiFetch(path);
      if (!r.ok) return 0;
      return asItems(await r.json()).length;
    },
  });
}

export function DashboardPage() {
  const { t } = useTranslation();
  const nav = useNavigate();
  const [ask, setAsk] = useState("");
  const companies = useCount("/api/v2/objects/base/company", ["company"]);
  const partners = useCount("/api/v2/objects/base/partner", ["partner"]);
  const users = useCount("/api/v2/admin/users", ["users"]);
  const modules = useCount("/api/v2/admin/modules", ["modules"]);
  const counts: Record<string, number | undefined> = {
    companies: companies.data,
    partners: partners.data,
    users: users.data,
    modules: modules.data,
  };

  return (
    <div className="space-y-8">
      <div>
        <h1 className="text-xl font-semibold tracking-tight">{t("nav.dashboard")}</h1>
        <p className="mt-1 text-sm text-zinc-500">{t("dash.engineReady")}</p>
      </div>
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        {TILES.map((tile) => (
          <Link key={tile.key} to={tile.href} className="block">
            <Card className="flex items-start justify-between transition-shadow hover:shadow-md">
              <div>
                <h2 className="text-xs font-semibold uppercase tracking-wide text-zinc-500">
                  {t(`dash.${tile.key}`)}
                </h2>
                <p className="mt-1 text-2xl font-semibold tabular-nums">{counts[tile.key] ?? "—"}</p>
              </div>
              <span className={`rounded-lg p-2 ${tile.tint}`}>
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
