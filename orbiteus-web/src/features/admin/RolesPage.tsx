import { useQuery } from "@tanstack/react-query";

import { CatalogNote, QueryTable } from "@/components/admin/QueryTable";
import { PageHeader } from "@/components/admin/PageHeader";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = { code: string; title: string };

export function RolesPage() {
  const q = useQuery({
    queryKey: ["admin", "roles"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/roles")).json()),
  });
  return (
    <div>
      <PageHeader
        title="Roles"
        description="Compiled from module access.toml. Grants are code, not a per-tenant overlay."
      />
      <CatalogNote>
        Roles are compiled from module access.toml. Assignment is per user (Users → Edit), not a tenant overlay.
      </CatalogNote>
      <QueryTable
        query={q}
        empty="No roles in the policy set."
        rowKey={(r) => r.code}
        columns={[
          { key: "code", header: "Code", cell: (r) => <code className="text-xs">{r.code}</code> },
          { key: "title", header: "Title", cell: (r) => r.title },
        ]}
      />
    </div>
  );
}
