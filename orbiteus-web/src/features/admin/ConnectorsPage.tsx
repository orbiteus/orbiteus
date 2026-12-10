import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { StatusBadge } from "@/components/admin/StatusBadge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = {
  id: string;
  name: string;
  connector_type: string;
  enabled: boolean;
  last_error?: string | null;
};

export function ConnectorsPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [name, setName] = useState("");
  const [baseUrl, setBaseUrl] = useState("");
  const q = useQuery({
    queryKey: ["admin", "connectors"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/connectors")).json()),
  });
  const create = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/admin/connectors", {
        method: "POST",
        body: JSON.stringify({
          connector_type: "http_json",
          name,
          config: { base_url: baseUrl, resources: {} },
        }),
      });
      if (!r.ok) throw new Error("create failed");
    },
    onSuccess: () => {
      setName("");
      setBaseUrl("");
      toast.success("Connector created");
      void qc.invalidateQueries({ queryKey: ["admin", "connectors"] });
    },
    onError: () => toast.error("Could not create connector"),
  });
  const patch = useMutation({
    mutationFn: async (p: { id: string; enabled: boolean }) => {
      const r = await apiFetch(`/api/v2/admin/connectors/${p.id}`, {
        method: "PATCH",
        body: JSON.stringify({ enabled: p.enabled }),
      });
      if (!r.ok) throw new Error("patch failed");
    },
    onSuccess: () => void qc.invalidateQueries({ queryKey: ["admin", "connectors"] }),
  });
  const sync = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/admin/connectors/${id}/sync`, { method: "POST", body: "{}" });
      if (!r.ok) throw new Error("sync failed");
    },
    onSuccess: () => toast.success("Sync started"),
    onError: () => toast.error("Sync failed"),
  });
  const remove = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/admin/connectors/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => {
      toast.success("Connector deleted");
      void qc.invalidateQueries({ queryKey: ["admin", "connectors"] });
    },
    onError: () => toast.error("Could not delete connector"),
  });

  return (
    <div className="space-y-6">
      <PageHeader title={t("nav.connectors")} description={t("pages.connectorsBody")} />
      <Card className="max-w-xl space-y-3">
        <p className="text-sm font-medium">Create</p>
        <div>
          <Label htmlFor="cn-name">Name</Label>
          <Input id="cn-name" value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <div>
          <Label htmlFor="cn-url">Base URL</Label>
          <Input id="cn-url" value={baseUrl} onChange={(e) => setBaseUrl(e.target.value)} />
        </div>
        <Button type="button" disabled={!name.trim() || !baseUrl.trim() || create.isPending} onClick={() => create.mutate()}>
          Create http_json
        </Button>
      </Card>
      <QueryTable
        query={q}
        empty="No connectors."
        rowKey={(r) => r.id}
        columns={[
          { key: "n", header: "Name", cell: (r) => r.name },
          { key: "t", header: "Type", cell: (r) => r.connector_type },
          {
            key: "e",
            header: "Enabled",
            cell: (r) => (
              <StatusBadge status={r.enabled ? "ok" : "disabled"} label={r.enabled ? "Enabled" : "Disabled"} />
            ),
          },
          { key: "err", header: "Last error", cell: (r) => r.last_error ?? "—" },
          {
            key: "s",
            header: "",
            cell: (r) => (
              <div className="flex flex-wrap gap-1">
                <Button size="sm" variant="outline" onClick={() => patch.mutate({ id: r.id, enabled: !r.enabled })}>
                  {r.enabled ? "Disable" : "Enable"}
                </Button>
                <Button size="sm" variant="outline" onClick={() => sync.mutate(r.id)}>
                  Sync
                </Button>
                <ConfirmDelete onConfirm={() => remove.mutate(r.id)} />
              </div>
            ),
          },
        ]}
      />
    </div>
  );
}
