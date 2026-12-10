import { useQuery } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { QueryTable } from "@/components/admin/QueryTable";
import { PageHeader } from "@/components/admin/PageHeader";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { matchesQuery } from "@/lib/filter";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = { code: string; title: string };

export function RolesPage() {
  const { t } = useTranslation();
  const [qtext, setQtext] = useState("");
  const q = useQuery({
    queryKey: ["admin", "roles"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/roles")).json()),
  });
  const rows = useMemo(
    () => (q.data ?? []).filter((r) => matchesQuery([r.code, r.title], qtext)),
    [q.data, qtext],
  );
  return (
    <div>
      <PageHeader title={t("nav.roles")} />
      <WorkplaceToolbar
        query={qtext}
        onQuery={setQtext}
        placeholder="Search…"
        count={q.isLoading ? undefined : rows.length}
      />
      <QueryTable
        query={q}
        rows={rows}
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
