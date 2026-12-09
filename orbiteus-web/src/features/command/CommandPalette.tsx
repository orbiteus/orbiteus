import { useQuery } from "@tanstack/react-query";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";

import { DASHBOARD_ITEM, NAV_I18N, SYSTEM_NAV } from "@/components/layout/nav";
import { ActionDialog, type ActionItem } from "@/features/command/ActionDialog";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

const EXTRA = [
  DASHBOARD_ITEM,
  { label: "Companies", href: "/admin/companies" },
  { label: "Partners", href: "/admin/partners" },
  { label: "Knowledge", href: "/knowledge" },
];

let openFn: (() => void) | null = null;

export function openCommandPalette(): void {
  openFn?.();
}

type AgentRow = { code: string; name?: string };

export function CommandPalette() {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const [action, setAction] = useState<ActionItem | null>(null);
  const nav = useNavigate();

  const actions = useQuery({
    queryKey: ["actions", "invocable"],
    enabled: open,
    queryFn: async () => asItems<ActionItem>(await (await apiFetch("/api/v2/actions")).json()),
  });
  const agents = useQuery({
    queryKey: ["agents", "usable"],
    enabled: open,
    queryFn: async () => asItems<AgentRow>(await (await apiFetch("/api/v2/agents")).json()),
  });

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

  const needle = q.trim().toLowerCase();
  const routes = useMemo(
    () =>
      [...EXTRA, ...SYSTEM_NAV.children.flatMap((g) => g.items)]
        .map((i) => ({
          ...i,
          shown: t(NAV_I18N[i.href] ?? "", { defaultValue: i.label }),
        }))
        .filter((i) => !needle || i.shown.toLowerCase().includes(needle)),
    [needle, t],
  );
  const actionHits = (actions.data ?? []).filter((a) => {
    if (!needle) return true;
    return `${a.id} ${a.title ?? ""} ${a.description ?? ""}`.toLowerCase().includes(needle);
  });
  const agentHits = (agents.data ?? []).filter((a) => {
    if (!needle) return true;
    return `${a.code} ${a.name ?? ""}`.toLowerCase().includes(needle);
  });

  if (!open && !action) return null;

  return (
    <>
      {open ? (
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
            <div className="max-h-80 overflow-y-auto text-sm">
              <p className="px-2 py-1 text-[10px] font-semibold tracking-wide text-zinc-400 uppercase">{t("cmdk.go")}</p>
              <ul>
                {routes.map((i) => (
                  <li key={i.href}>
                    <button
                      type="button"
                      className="w-full rounded px-2 py-1.5 text-left hover:bg-zinc-100"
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
              <p className="mt-2 px-2 py-1 text-[10px] font-semibold tracking-wide text-zinc-400 uppercase">
                {t("cmdk.actions")}
              </p>
              <ul>
                {actionHits.length === 0 ? (
                  <li className="px-2 py-1 text-zinc-400">{t("empty")}</li>
                ) : (
                  actionHits.map((a) => (
                    <li key={a.id}>
                      <button
                        type="button"
                        className="w-full rounded px-2 py-1.5 text-left hover:bg-zinc-100"
                        onClick={() => {
                          setAction(a);
                          setOpen(false);
                        }}
                      >
                        {a.title ?? a.id}
                      </button>
                    </li>
                  ))
                )}
              </ul>
              <p className="mt-2 px-2 py-1 text-[10px] font-semibold tracking-wide text-zinc-400 uppercase">
                {t("cmdk.agents")}
              </p>
              <ul>
                {agentHits.map((a) => (
                  <li key={a.code}>
                    <button
                      type="button"
                      className="w-full rounded px-2 py-1.5 text-left hover:bg-zinc-100"
                      onClick={() => {
                        nav(`/assistant?agent=${encodeURIComponent(a.code)}`);
                        setOpen(false);
                      }}
                    >
                      {a.name ?? a.code}
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          </div>
        </div>
      ) : null}
      {action ? <ActionDialog action={action} onClose={() => setAction(null)} /> : null}
    </>
  );
}
