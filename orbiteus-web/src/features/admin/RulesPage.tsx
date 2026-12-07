import { useQuery } from "@tanstack/react-query";

import { apiFetch } from "@/lib/http";

export function RulesPage() {
  const q = useQuery({
    queryKey: ["admin-rules"],
    queryFn: async () => {
      const r = await apiFetch("/api/v2/admin/rules");
      if (!r.ok) return { items: [] as { role: string; object: string; op: string }[] };
      return r.json();
    },
  });
  const items = (q.data?.items ?? []) as { role: string; object: string; op: string }[];
  return (
    <div>
      <h1 className="mb-4 text-xl font-semibold">Rules</h1>
      {items.length === 0 ? (
        <p className="text-sm text-zinc-500">No row-filter rules.</p>
      ) : (
        <ul className="space-y-1 text-sm">
          {items.map((row) => (
            <li key={`${row.role}:${row.object}:${row.op}`} className="font-mono text-xs">
              {row.role} · {row.object} · {row.op}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
