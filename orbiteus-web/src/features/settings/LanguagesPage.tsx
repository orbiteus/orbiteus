import { useTranslation } from "react-i18next";

import { PageHeader } from "@/components/admin/PageHeader";
import { Card } from "@/components/ui/card";

const LANGS = [
  { code: "en", label: "English", native: "English" },
  { code: "pl", label: "Polski", native: "Polski" },
  { code: "de", label: "Deutsch", native: "Deutsch" },
  { code: "fr", label: "Français", native: "Français" },
];

export function LanguagesPage() {
  const { i18n } = useTranslation();
  return (
    <div>
      <PageHeader title="Languages" description="en, pl, de, fr — same catalogs as 1.x locales. Click to switch the workplace UI." />
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        {LANGS.map((l) => {
          const on = i18n.language?.startsWith(l.code);
          return (
            <button key={l.code} type="button" onClick={() => void i18n.changeLanguage(l.code)}>
              <Card className={on ? "border-zinc-900 ring-1 ring-zinc-900" : ""}>
                <p className="text-xs font-semibold uppercase tracking-wide text-zinc-500">{l.code}</p>
                <p className="mt-1 text-lg font-semibold">{l.native}</p>
                <p className="mt-1 text-sm text-zinc-500">{on ? "Active" : "Switch"}</p>
              </Card>
            </button>
          );
        })}
      </div>
    </div>
  );
}
