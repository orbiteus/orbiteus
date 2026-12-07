import { useTranslation } from "react-i18next";
import { useLocation } from "react-router";

export function PlaceholderPage({ title }: { title: string }) {
  const { t } = useTranslation();
  const loc = useLocation();
  return (
    <div>
      <h1 className="text-xl font-semibold">{title}</h1>
      <p className="mt-2 text-sm text-zinc-500">{t("comingSoon")}</p>
      <p className="mt-1 font-mono text-xs text-zinc-400">{loc.pathname}</p>
    </div>
  );
}
