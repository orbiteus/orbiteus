import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { CatalogNote, QueryTable } from "@/components/admin/QueryTable";
import { PageHeader } from "@/components/admin/PageHeader";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = { object: string; field: string; period_key: string; next_value: number };

export function SequencesPage() {
  const { t } = useTranslation();
  const q = useQuery({
    queryKey: ["admin", "sequences"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/sequences")).json()),
  });
  return (
    <div>
      <PageHeader title={t("nav.sequences")} description={t("pages.sequencesBody")} />
      <CatalogNote>
        Counters increment when documents are created. They appear after the first numbered record.
      </CatalogNote>
      <QueryTable
        query={q}
        empty="No sequence counters yet."
        rowKey={(r) => `${r.object}:${r.field}:${r.period_key}`}
        columns={[
          { key: "o", header: "Object", cell: (r) => <code className="text-xs">{r.object}</code> },
          { key: "f", header: "Field", cell: (r) => r.field },
          { key: "p", header: "Period", cell: (r) => r.period_key },
          { key: "n", header: "Next", cell: (r) => String(r.next_value) },
        ]}
      />
    </div>
  );
}
