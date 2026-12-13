import { useTranslation } from "react-i18next";
import { Link, useLocation } from "react-router";

import { NAV_I18N, SYSTEM_NAV } from "@/components/layout/nav";

const LABELS: Record<string, string> = {
  "/home": "Dashboard",
  "/assistant": "Agent Console",
  "/settings/security": "Security",
  "/settings/languages": "Languages",
  "/admin/companies": "Companies",
};

for (const section of SYSTEM_NAV.children) {
  for (const item of section.items) {
    LABELS[item.href] = item.label;
  }
}

function crumbs(pathname: string): { href: string; label: string }[] {
  const exact = LABELS[pathname];
  if (exact) return [{ href: pathname, label: exact }];
  const parts = pathname.split("/").filter(Boolean);
  if (parts[0] === "admin" && parts[1] === "companies") {
    const last = parts[2] === "new" ? "New" : "Edit";
    return [
      { href: "/admin/companies", label: "Companies" },
      { href: pathname, label: last },
    ];
  }
  if (parts[0] === "admin" && parts[1] === "users") {
    const last = parts[2] === "new" ? "New" : "Edit";
    return [
      { href: "/admin/users", label: "Users" },
      { href: pathname, label: last },
    ];
  }
  if (parts[0] === "admin" && parts[1] === "webhooks") {
    const last = parts[2] === "new" ? "New" : "Edit";
    return [
      { href: "/admin/webhooks", label: "Webhooks" },
      { href: pathname, label: last },
    ];
  }
  return [{ href: pathname, label: pathname }];
}

export function Breadcrumbs() {
  const loc = useLocation();
  const { t } = useTranslation();
  const trail = crumbs(loc.pathname);
  const labelOf = (href: string, fallback: string) =>
    NAV_I18N[href] ? t(NAV_I18N[href]) : fallback;
  return (
    <nav className="flex items-center gap-2 text-sm text-zinc-500" aria-label="Breadcrumb">
      <Link to="/home" className="hover:text-zinc-900">
        {t("nav.dashboard")}
      </Link>
      {loc.pathname !== "/home"
        ? trail.map((c) => (
            <span key={c.href} className="flex items-center gap-2">
              <span>/</span>
              <span className="font-medium text-zinc-900">{labelOf(c.href, c.label)}</span>
            </span>
          ))
        : null}
    </nav>
  );
}
