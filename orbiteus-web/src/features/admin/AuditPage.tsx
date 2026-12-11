import { useQuery } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { matchesQuery } from "@/lib/filter";
import { StatusBadge } from "@/components/admin/StatusBadge";
import { formatWhen } from "@/lib/format";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = {
  id: string;
  created_at?: string;
  actor?: string;
  operation?: string;
  object?: string;
  outcome?: string;
};

export function AuditPage() {
  const { t } = useTranslation();
  const [qtext, setQtext] = useState("");
  const q = useQuery({
    queryKey: ["admin", "audit"],
    queryFn: async () =>
      asItems<Row>(await (await apiFetch("/api/v2/admin/audit?limit=50")).json()),
  });
  const rows = useMemo(
    () =>
      (q.data ?? []).filter((r) =>
        matchesQuery([r.actor, r.operation, r.object, r.outcome], qtext),
      ),
    [q.data, qtext],
  );
  return (
    <div>
      <PageHeader title={t("nav.audit")} />
      <WorkplaceToolbar
        query={qtext}
        onQuery={setQtext}
        placeholder="Search…"
        count={q.isLoading ? undefined : rows.length}
      />
      <QueryTable
        query={q}
        rows={rows}
        empty={t("ui.emptyAudit")}
        rowKey={(r) => r.id}
        columns={[
          { key: "t", header: "When", cell: (r) => formatWhen(r.created_at) },
          { key: "a", header: "Actor", cell: (r) => r.actor ?? "—" },
          { key: "op", header: "Operation", cell: (r) => r.operation ?? "—" },
          { key: "o", header: "Object", cell: (r) => r.object ?? "—" },
          {
            key: "out",
            header: "Outcome",
            cell: (r) => (
              <StatusBadge
                status={r.outcome === "ok" || r.outcome === "success" ? "ok" : r.outcome === "error" ? "error" : "unknown"}
                label={r.outcome ?? "—"}
              />
            ),
          },
        ]}
      />
    </div>
  );
}
