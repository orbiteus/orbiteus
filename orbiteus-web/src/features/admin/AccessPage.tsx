import { useQuery } from "@tanstack/react-query";

import { apiFetch } from "@/lib/http";

export function AccessPage() {
  const q = useQuery({
    queryKey: ["admin-access"],
    queryFn: async () => {
      const r = await apiFetch("/api/v2/admin/access");
      if (!r.ok) return { items: [] as { role: string; object: string; ops: string[] }[] };
      return r.json();
    },
  });
  const items = (q.data?.items ?? []) as { role: string; object: string; ops: string[] }[];
  return (
    <div>
      <h1 className="mb-4 text-xl font-semibold">Access rights</h1>
      {items.length === 0 ? (
        <p className="text-sm text-zinc-500">No grants.</p>
      ) : (
        <table className="w-full text-left text-sm">
          <thead>
            <tr>
              <th className="border-b py-1">Role</th>
              <th className="border-b py-1">Object</th>
              <th className="border-b py-1">Ops</th>
            </tr>
          </thead>
          <tbody>
            {items.map((row) => (
              <tr key={`${row.role}:${row.object}`}>
                <td className="py-1 font-mono text-xs">{row.role}</td>
                <td className="py-1 font-mono text-xs">{row.object}</td>
                <td className="py-1">{(row.ops ?? []).join(", ")}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
