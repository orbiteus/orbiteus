import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = { id: string; name?: string; title?: string };

export function RecordPicker({
  object,
  id,
  value,
  onChange,
}: {
  object: string;
  id: string;
  value: string;
  onChange: (id: string) => void;
}) {
  const { t } = useTranslation();
  const [moduleName, obj] = object.split(".");
  const q = useQuery({
    queryKey: ["picker", object],
    enabled: Boolean(moduleName && obj),
    queryFn: async () =>
      asItems<Row>(
        await (
          await apiFetch(`/api/v2/objects/${moduleName}/${obj}?limit=50`)
        ).json(),
      ),
  });
  return (
    <select
      id={id}
      className="mt-1 w-full rounded-md border border-zinc-200 px-2 py-1.5 text-sm"
      value={value}
      onChange={(e) => onChange(e.target.value)}
      aria-label={t("cmdk.pickRecord")}
    >
      <option value="">—</option>
      {(q.data ?? []).map((r) => (
        <option key={r.id} value={r.id}>
          {r.name ?? r.title ?? r.id}
        </option>
      ))}
    </select>
  );
}
