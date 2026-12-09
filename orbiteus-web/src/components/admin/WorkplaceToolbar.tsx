import type { ReactNode } from "react";
import { Search } from "lucide-react";

import { Input } from "@/components/ui/input";

export function WorkplaceToolbar({
  query,
  onQuery,
  placeholder = "Search…",
  count,
  children,
}: {
  query: string;
  onQuery: (q: string) => void;
  placeholder?: string;
  count?: number;
  children?: ReactNode;
}) {
  return (
    <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
      <div className="relative max-w-sm flex-1">
        <Search className="pointer-events-none absolute top-1/2 left-2.5 h-4 w-4 -translate-y-1/2 text-zinc-400" />
        <Input
          value={query}
          onChange={(e) => onQuery(e.target.value)}
          placeholder={placeholder}
          className="pl-8"
          aria-label="Search list"
        />
      </div>
      <div className="flex flex-wrap items-center gap-3">
        {count != null ? (
          <span className="text-sm whitespace-nowrap text-zinc-500">
            {count} {count === 1 ? "record" : "records"}
          </span>
        ) : null}
        {children}
      </div>
    </div>
  );
}
