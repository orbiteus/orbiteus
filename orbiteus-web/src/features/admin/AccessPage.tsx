import { useQuery } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { QueryTable } from "@/components/admin/QueryTable";
import { PageHeader } from "@/components/admin/PageHeader";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { matchesQuery } from "@/lib/filter";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = { role: string; object: string; ops: string[] };

export function AccessPage() {
  const { t } = useTranslation();
  const [qtext, setQtext] = useState("");
  const q = useQuery({
    queryKey: ["admin-access"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/access")).json()),
  });
  const rows = useMemo(
    () =>
      (q.data ?? []).filter((r) => matchesQuery([r.role, r.object, (r.ops ?? []).join(" ")], qtext)),
    [q.data, qtext],
  );
  return (
    <div>
      <PageHeader title={t("nav.access")} />
      <WorkplaceToolbar
        query={qtext}
        onQuery={setQtext}
        placeholder="Search…"
        count={q.isLoading ? undefined : rows.length}
      />
      <QueryTable
        query={q}
        rows={rows}
        empty={t("ui.emptyGrants")}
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
