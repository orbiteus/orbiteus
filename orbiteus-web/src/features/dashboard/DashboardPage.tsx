import { useTranslation } from "react-i18next";
import { Link } from "react-router";

import { Card } from "@/components/ui/card";

const TILES = [
  { key: "companies" as const, href: "/admin/companies" },
  { key: "users" as const, href: "/admin/users" },
  { key: "modules" as const, href: "/admin/modules" },
];

export function DashboardPage() {
  const { t } = useTranslation();
  return (
    <div className="space-y-8">
      <h1 className="text-xl font-semibold">{t("dash.title", { defaultValue: "Dashboard" })}</h1>
      <div className="grid gap-4 md:grid-cols-3">
        {TILES.map((tile) => (
          <Link key={tile.key} to={tile.href}>
            <Card className="hover:bg-zinc-50">
              <h2 className="text-lg font-semibold">{t(`dash.${tile.key}`)}</h2>
            </Card>
          </Link>
        ))}
      </div>
      <section>
        <h2 className="mb-2 text-sm font-semibold">{t("dash.aiStrip")}</h2>
        <p className="text-sm text-zinc-500">{t("dash.aiEmpty")}</p>
      </section>
      <section>
        <h2 className="mb-2 text-sm font-semibold">{t("dash.quick")}</h2>
        <ul className="flex gap-4 text-sm">
          {TILES.map((tile) => (
            <li key={tile.key}>
              <Link className="underline" to={tile.href}>
                {t(`dash.${tile.key}`)}
              </Link>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
