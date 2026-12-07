import { useQuery } from "@tanstack/react-query";

import { apiFetch } from "@/lib/http";

export function KernelListPage({
  title,
  path,
}: {
  title: string;
  path: string;
}) {
  const q = useQuery({
    queryKey: [path],
    queryFn: async () => {
      const r = await apiFetch(path);
      if (!r.ok) return { items: [] as unknown[] };
      return r.json();
    },
  });
  const items = (q.data?.items ?? q.data ?? []) as unknown[];
  const rows = Array.isArray(items) ? items : [];
  return (
    <div>
      <h1 className="mb-4 text-xl font-semibold">{title}</h1>
      {q.isLoading ? (
        <p className="text-sm text-zinc-500">Loading…</p>
      ) : rows.length === 0 ? (
        <p className="text-sm text-zinc-500">No rows.</p>
      ) : (
        <pre className="overflow-auto rounded border border-zinc-200 p-3 text-xs">
          {JSON.stringify(rows, null, 2)}
        </pre>
      )}
    </div>
  );
}
