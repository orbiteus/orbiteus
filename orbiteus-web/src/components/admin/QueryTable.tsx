import type { UseQueryResult } from "@tanstack/react-query";

import { DataTable, type Column } from "@/components/admin/DataTable";
import { ErrorState, LoadingState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui/button";

export function QueryTable<T>({
  query,
  columns,
  rowKey,
  empty,
}: {
  query: UseQueryResult<T[]>;
  columns: Column<T>[];
  rowKey: (row: T) => string;
  empty: string;
}) {
  if (query.isLoading) {
    return <LoadingState message="Loading…" />;
  }
  if (query.isError) {
    const message = query.error instanceof Error ? query.error.message : "Could not load this list.";
    return (
      <div className="space-y-3">
        <ErrorState message={message} />
        <Button type="button" size="sm" variant="outline" onClick={() => void query.refetch()}>
          Retry
        </Button>
      </div>
    );
  }
  return <DataTable columns={columns} rows={query.data ?? []} rowKey={rowKey} empty={empty} />;
}

export function CatalogNote({ children }: { children: string }) {
  return <p className="mb-4 text-sm text-zinc-500">{children}</p>;
}
