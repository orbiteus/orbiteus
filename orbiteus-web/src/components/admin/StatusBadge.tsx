import { cn } from "@/lib/utils";

export function StatusBadge({
  status,
  label,
}: {
  status: string;
  label?: string;
}) {
  const tone =
    status === "ok" || status === "healthy" || status === "active" || status === "enabled" || status === "yes"
      ? "bg-emerald-50 text-emerald-800"
      : status === "no" || status === "disabled" || status === "skipped"
        ? "bg-zinc-100 text-zinc-600"
        : status === "error" || status === "failed" || status === "down" || status === "degraded"
          ? "bg-red-50 text-red-800"
          : "bg-amber-50 text-amber-800";
  return (
    <span className={cn("inline-flex rounded-full px-2 py-0.5 text-xs font-medium", tone)}>
      {label ?? status}
    </span>
  );
}
