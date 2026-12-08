import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";

import {
  DASHBOARD_ITEM,
  INBOUND_ITEM,
  KNOWLEDGE_ITEM,
  NAV_I18N,
  SYSTEM_NAV,
} from "@/components/layout/nav";

const EXTRA = [
  DASHBOARD_ITEM,
  INBOUND_ITEM,
  KNOWLEDGE_ITEM,
  { label: "Companies", href: "/admin/companies" },
];

let openFn: (() => void) | null = null;

export function openCommandPalette(): void {
  openFn?.();
}

export function CommandPalette() {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const nav = useNavigate();

  useEffect(() => {
    openFn = () => setOpen(true);
    return () => {
      openFn = null;
    };
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setOpen((v) => !v);
        setQ("");
      }
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  if (!open) return null;
  const items = [...EXTRA, ...SYSTEM_NAV.children.flatMap((g) => g.items)]
    .map((i) => ({
      ...i,
      shown: t(NAV_I18N[i.href] ?? "", { defaultValue: i.label }),
    }))
    .filter((i) => i.shown.toLowerCase().includes(q.toLowerCase()));
  return (
    <div className="fixed inset-0 z-50 bg-black/40" onClick={() => setOpen(false)}>
      <div
        className="mx-auto mt-24 w-full max-w-lg rounded-lg border border-zinc-200 bg-white p-3 shadow-xl"
        onClick={(e) => e.stopPropagation()}
      >
        <input
          autoFocus
          className="mb-2 w-full rounded-md border border-zinc-200 px-3 py-2 text-sm outline-none focus:ring-2"
          placeholder={t("shell.search")}
          value={q}
          onChange={(e) => setQ(e.target.value)}
        />
        <ul className="max-h-80 overflow-y-auto">
          {items.map((i) => (
            <li key={i.href}>
              <button
                className="w-full rounded px-2 py-1.5 text-left text-sm hover:bg-zinc-100"
                onClick={() => {
                  nav(i.href);
                  setOpen(false);
                }}
              >
                {i.shown}
              </button>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
