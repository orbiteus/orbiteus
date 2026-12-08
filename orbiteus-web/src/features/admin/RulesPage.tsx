import { useQuery } from "@tanstack/react-query";

import { CatalogNote, QueryTable } from "@/components/admin/QueryTable";
import { PageHeader } from "@/components/admin/PageHeader";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = { role: string; object: string; op: string };

export function RulesPage() {
  const q = useQuery({
    queryKey: ["admin-rules"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/rules")).json()),
  });
  return (
    <div>
      <PageHeader
        title="Rules"
        description="Row filters (record rules) compiled from module security TOML."
      />
      <CatalogNote>
        Record rules are compiled from module security TOML (read-only in the workplace).
      </CatalogNote>
      <QueryTable
        query={q}
        empty="No row-filter rules."
        rowKey={(r) => `${r.role}:${r.object}:${r.op}`}
        columns={[
          { key: "role", header: "Role", cell: (r) => <code className="text-xs">{r.role}</code> },
          { key: "obj", header: "Object", cell: (r) => <code className="text-xs">{r.object}</code> },
          { key: "op", header: "Op", cell: (r) => r.op },
        ]}
      />
    </div>
  );
}
