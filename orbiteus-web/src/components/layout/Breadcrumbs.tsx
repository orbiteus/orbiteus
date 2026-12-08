import { Link, useLocation } from "react-router";

import { SYSTEM_NAV } from "@/components/layout/nav";

const LABELS: Record<string, string> = {
  "/": "Dashboard",
  "/inbound": "Inbound",
  "/knowledge": "Knowledge",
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

export function Breadcrumbs() {
  const loc = useLocation();
  const label = LABELS[loc.pathname] ?? loc.pathname;
  return (
    <nav className="flex items-center gap-2 text-sm text-zinc-500" aria-label="Breadcrumb">
      <Link to="/" className="hover:text-zinc-900">
        Dashboard
      </Link>
      {loc.pathname !== "/" ? (
        <>
          <span>/</span>
          <span className="font-medium text-zinc-900">{label}</span>
        </>
      ) : null}
    </nav>
  );
}
