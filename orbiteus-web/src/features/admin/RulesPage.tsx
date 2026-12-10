import { useQuery } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { QueryTable } from "@/components/admin/QueryTable";
import { PageHeader } from "@/components/admin/PageHeader";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { matchesQuery } from "@/lib/filter";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = { role: string; object: string; op: string };

export function RulesPage() {
  const { t } = useTranslation();
  const [qtext, setQtext] = useState("");
  const q = useQuery({
    queryKey: ["admin-rules"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/rules")).json()),
  });
  const rows = useMemo(
    () => (q.data ?? []).filter((r) => matchesQuery([r.role, r.object, r.op], qtext)),
    [q.data, qtext],
  );
  return (
    <div>
      <PageHeader title={t("nav.rules")} />
      <WorkplaceToolbar
        query={qtext}
        onQuery={setQtext}
        placeholder="Search…"
        count={q.isLoading ? undefined : rows.length}
      />
      <QueryTable
        query={q}
        rows={rows}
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
