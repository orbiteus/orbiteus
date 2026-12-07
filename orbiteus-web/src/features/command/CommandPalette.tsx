import { useEffect, useState } from "react";
import { useNavigate } from "react-router";

import { SYSTEM_NAV } from "@/components/layout/nav";

export function CommandPalette() {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const nav = useNavigate();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setOpen((v) => !v);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  if (!open) return null;
  const items = SYSTEM_NAV.children.flatMap((g) => g.items).filter((i) =>
    i.label.toLowerCase().includes(q.toLowerCase()),
  );
  return (
    <div className="fixed inset-0 z-50 bg-black/40" onClick={() => setOpen(false)}>
      <div
        className="mx-auto mt-24 w-full max-w-lg rounded bg-white p-3 shadow"
        onClick={(e) => e.stopPropagation()}
      >
        <input
          autoFocus
          className="mb-2 w-full rounded border px-2 py-1"
          placeholder="Go to…"
          value={q}
          onChange={(e) => setQ(e.target.value)}
        />
        <ul>
          {items.map((i) => (
            <li key={i.href}>
              <button
                className="w-full px-2 py-1 text-left text-sm hover:bg-zinc-100"
                onClick={() => {
                  nav(i.href);
                  setOpen(false);
                }}
              >
                {i.label}
              </button>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
