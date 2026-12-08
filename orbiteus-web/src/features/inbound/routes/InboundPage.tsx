import { useState } from "react";
import { useTranslation } from "react-i18next";

import { DataTable } from "@/components/admin/DataTable";
import { PageHeader } from "@/components/admin/PageHeader";
import { EmptyState, ErrorState, LoadingState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useInvokeAction } from "@/features/inbound/api";

type ShortageRow = { id: string; sku: string; missing_qty: string; supplier_id: string };

export function InboundPage() {
  const { t } = useTranslation("inbound");
  const [date, setDate] = useState(() => new Date().toISOString().slice(0, 10));
  const query = useInvokeAction("inbound.query_shortages");
  const rows = (query.data?.output?.items ?? []) as ShortageRow[];

  return (
    <div className="space-y-4">
      <PageHeader title={t("title")} description="Shortage query for the inbound recipe module." />
      <div className="flex gap-2">
        <Input
          type="date"
          value={date}
          onChange={(e) => setDate(e.target.value)}
          className="w-48"
        />
        <Button onClick={() => query.mutate({ date })} disabled={query.isPending}>
          {t("load")}
        </Button>
      </div>
      {query.isPending ? <LoadingState message="Loading shortages…" /> : null}
      {query.isError ? <ErrorState message="Could not load shortages." /> : null}
      {query.isSuccess && rows.length === 0 ? <EmptyState message="No shortages for this date." /> : null}
      {rows.length > 0 ? (
        <DataTable
          empty=""
          rows={rows}
          rowKey={(r) => r.id}
          columns={[
            { key: "sku", header: t("sku"), cell: (r) => r.sku },
            { key: "m", header: t("missing"), cell: (r) => r.missing_qty },
          ]}
        />
      ) : null}
    </div>
  );
}
