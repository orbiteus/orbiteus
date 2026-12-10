import { useQuery } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { QueryTable } from "@/components/admin/QueryTable";
import { PageHeader } from "@/components/admin/PageHeader";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { matchesQuery } from "@/lib/filter";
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
  const { t } = useTranslation();
  const [qtext, setQtext] = useState("");
  const q = useQuery({
    queryKey: ["admin", "schema-objects"],
    queryFn: async () =>
      asItems<Row>(await (await apiFetch("/api/v2/schema/objects")).json()),
  });
  const rows = useMemo(
    () => (q.data ?? []).filter((r) => matchesQuery([r.id, r.label], qtext)),
    [q.data, qtext],
  );
  return (
    <div>
      <PageHeader title={t("nav.models")} />
      <WorkplaceToolbar
        query={qtext}
        onQuery={setQtext}
        placeholder="Search…"
        count={q.isLoading ? undefined : rows.length}
      />
      <QueryTable
        query={q}
        rows={rows}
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
