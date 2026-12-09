import { Languages } from "lucide-react";
import { useTranslation } from "react-i18next";

import { Card } from "@/components/ui/card";
import { canonicalLocale, persistLocaleAndReload, readLocaleCookie } from "@/lib/locale";

const LANGS = [
  { code: "en", label: "English", native: "English", source: "core" },
  { code: "pl", label: "Polski", native: "Polski", source: "core" },
  { code: "de", label: "Deutsch", native: "Deutsch", source: "core" },
  { code: "fr", label: "Français", native: "Français", source: "core" },
] as const;

export function LanguagesPage() {
  const { t } = useTranslation();
  const active = readLocaleCookie() ?? canonicalLocale(document.documentElement.lang);
  return (
    <div className="space-y-6">
      <div className="flex items-start gap-3">
        <span className="rounded-md bg-zinc-100 p-2 text-zinc-800">
          <Languages className="h-5 w-5" />
        </span>
        <div>
          <h1 className="text-xl font-semibold tracking-tight">{t("languagesPage.title")}</h1>
          <p className="mt-1 max-w-2xl text-sm text-zinc-500">{t("languagesPage.body")}</p>
        </div>
      </div>
      <Card className="overflow-hidden p-0">
        <table className="w-full text-sm">
          <thead className="bg-zinc-50 text-left text-xs tracking-wide text-zinc-500 uppercase">
            <tr>
              <th className="px-4 py-2 font-medium">{t("languagesPage.code")}</th>
              <th className="px-4 py-2 font-medium">{t("languagesPage.label")}</th>
              <th className="px-4 py-2 font-medium">{t("languagesPage.source")}</th>
              <th className="px-4 py-2 font-medium">{t("languagesPage.status")}</th>
            </tr>
          </thead>
          <tbody>
            {LANGS.map((l) => {
              const on = active === l.code;
              return (
                <tr
                  key={l.code}
                  className="cursor-pointer border-t border-zinc-100 hover:bg-zinc-50"
                  onClick={() => void persistLocaleAndReload(l.code)}
                >
                  <td className="px-4 py-2 font-mono text-xs">{l.code}</td>
                  <td className="px-4 py-2">{l.native}</td>
                  <td className="px-4 py-2 text-zinc-500">{l.source}</td>
                  <td className="px-4 py-2">
                    {on ? t("languagesPage.active") : t("languagesPage.switch")}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </Card>
    </div>
  );
}
