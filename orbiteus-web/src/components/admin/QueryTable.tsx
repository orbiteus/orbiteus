import type { UseQueryResult } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { DataTable, type Column } from "@/components/admin/DataTable";
import { ErrorState, LoadingState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui/button";

export function QueryTable<T>({
  query,
  columns,
  rowKey,
  empty,
  rows,
  onRowClick,
}: {
  query: UseQueryResult<T[]>;
  columns: Column<T>[];
  rowKey: (row: T) => string;
  empty: string;
  rows?: T[];
  onRowClick?: (row: T) => void;
}) {
  const { t } = useTranslation();
  if (query.isLoading) {
    return <LoadingState message={t("ui.loading")} />;
  }
  if (query.isError) {
    const message =
      query.error instanceof Error ? query.error.message : t("ui.loadFailed");
    return (
      <div className="space-y-3">
        <ErrorState message={message} />
        <Button type="button" size="sm" variant="outline" onClick={() => void query.refetch()}>
          {t("ui.retry")}
        </Button>
      </div>
    );
  }
  return (
    <DataTable
      columns={columns}
      rows={rows ?? query.data ?? []}
      rowKey={rowKey}
      empty={empty}
      onRowClick={onRowClick}
    />
  );
}

export function CatalogNote({ children }: { children: string }) {
  return <p className="mb-4 text-sm text-zinc-500">{children}</p>;
}
