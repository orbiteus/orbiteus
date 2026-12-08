import { useQuery } from "@tanstack/react-query";

import { CatalogNote, QueryTable } from "@/components/admin/QueryTable";
import { PageHeader } from "@/components/admin/PageHeader";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = { role: string; object: string; ops: string[] };

export function AccessPage() {
  const q = useQuery({
    queryKey: ["admin-access"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/access")).json()),
  });
  return (
    <div>
      <PageHeader
        title="Access rights"
        description="Compiled grant matrix from access.toml (role × object × ops)."
      />
      <CatalogNote>
        Grants are compiled from access.toml. To change them, edit the module policy and reload — this is not a row store.
      </CatalogNote>
      <QueryTable
        query={q}
        empty="No grants."
        rowKey={(r) => `${r.role}:${r.object}`}
        columns={[
          { key: "role", header: "Role", cell: (r) => <code className="text-xs">{r.role}</code> },
          { key: "obj", header: "Object", cell: (r) => <code className="text-xs">{r.object}</code> },
          {
            key: "ops",
            header: "Ops",
            cell: (r) => (
              <span className="flex flex-wrap gap-1">
                {(r.ops ?? []).map((op) => (
                  <span key={op} className="rounded-full bg-zinc-100 px-2 py-0.5 text-xs">
                    {op}
                  </span>
                ))}
              </span>
            ),
          },
        ]}
      />
    </div>
  );
}
