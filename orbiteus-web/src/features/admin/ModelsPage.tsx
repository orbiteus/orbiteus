import { useQuery } from "@tanstack/react-query";

import { CatalogNote, QueryTable } from "@/components/admin/QueryTable";
import { PageHeader } from "@/components/admin/PageHeader";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = {
  id: string;
  label: string;
  description: string;
  title_field: string;
  ops: string[];
  fields: { name: string }[];
};

export function ModelsPage() {
  const q = useQuery({
    queryKey: ["admin", "schema-objects"],
    queryFn: async () =>
      asItems<Row>(await (await apiFetch("/api/v2/schema/objects")).json()),
  });
  return (
    <div>
      <PageHeader
        title="Models"
        description="Registry objects this principal can read, with allowed operations."
      />
      <CatalogNote>
        Object registry from loaded modules. Fields and ops are schema, not tenant CRUD.
      </CatalogNote>
      <QueryTable
        query={q}
        empty="No readable objects."
        rowKey={(r) => r.id}
        columns={[
          { key: "id", header: "Object", cell: (r) => <code className="text-xs">{r.id}</code> },
          { key: "l", header: "Label", cell: (r) => r.label },
          { key: "ops", header: "Ops", cell: (r) => (r.ops ?? []).join(", ") },
          { key: "f", header: "Fields", cell: (r) => String((r.fields ?? []).length) },
        ]}
      />
    </div>
  );
}
