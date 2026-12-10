import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { matchesQuery } from "@/lib/filter";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = { key: string; value: unknown };

const KEYS = ["audit.retention_days", "mail.reply_to"];

export function ParametersPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const q = useQuery({
    queryKey: ["admin", "settings"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/settings")).json()),
  });
  const [qtext, setQtext] = useState("");
  const [key, setKey] = useState(KEYS[0]);
  const [value, setValue] = useState("90");

  const rows = useMemo(
    () => (q.data ?? []).filter((r) => matchesQuery([r.key, JSON.stringify(r.value)], qtext)),
    [q.data, qtext],
  );

  const save = useMutation({
    mutationFn: async () => {
      let parsed: unknown = value;
      if (key === "audit.retention_days") parsed = Number(value);
      else parsed = value;
      const r = await apiFetch(`/api/v2/admin/settings/${encodeURIComponent(key)}`, {
        method: "PUT",
        body: JSON.stringify({ value: parsed }),
      });
      if (!r.ok) throw new Error("save failed");
    },
    onSuccess: () => {
      toast.success("Parameter saved");
      void qc.invalidateQueries({ queryKey: ["admin", "settings"] });
    },
    onError: () => toast.error("Could not save parameter"),
  });

  return (
    <div className="space-y-6">
      <PageHeader title={t("nav.parameters")} />
      <WorkplaceToolbar
        query={qtext}
        onQuery={setQtext}
        placeholder="Search…"
        count={q.isLoading ? undefined : rows.length}
      />
      <Card className="max-w-xl space-y-3">
        <div>
          <Label htmlFor="param-key">Key</Label>
          <select
            id="param-key"
            className="mt-1 h-9 w-full rounded-md border border-zinc-200 px-2 text-sm"
            value={key}
            onChange={(e) => setKey(e.target.value)}
          >
            {KEYS.map((k) => (
              <option key={k} value={k}>
                {k}
              </option>
            ))}
          </select>
        </div>
        <div>
          <Label htmlFor="param-val">Value</Label>
          <Input id="param-val" value={value} onChange={(e) => setValue(e.target.value)} />
        </div>
        <Button type="button" onClick={() => save.mutate()}>
          Save
        </Button>
      </Card>
      <QueryTable
        query={q}
        rows={rows}
        empty="No tenant settings stored yet."
        rowKey={(r) => r.key}
        columns={[
          {
            key: "k",
            header: "Key",
            cell: (r) => (
              <button
                type="button"
                className="font-mono text-xs underline"
                onClick={() => {
                  setKey(r.key);
                  setValue(typeof r.value === "string" ? r.value : JSON.stringify(r.value));
                }}
              >
                {r.key}
              </button>
            ),
          },
          {
            key: "v",
            header: "Value",
            cell: (r) => <code className="text-xs">{JSON.stringify(r.value)}</code>,
          },
        ]}
      />
    </div>
  );
}
