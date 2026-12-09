import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { RecordDialog } from "@/components/admin/RecordDialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { api } from "@/lib/api";
import { asItems } from "@/lib/json";
import { toProblem } from "@/lib/problem";

export function TokensPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [name, setName] = useState("ci");
  const [once, setOnce] = useState<string | null>(null);
  const list = useQuery({
    queryKey: ["auth", "tokens"],
    queryFn: async () => {
      const { data, error } = await api.GET("/api/v2/auth/tokens");
      if (error) throw toProblem(error);
      return asItems<{ id: string; name?: string; prefix?: string }>(data);
    },
  });
  const create = useMutation({
    mutationFn: async () => {
      const { data, error } = await api.POST("/api/v2/auth/tokens", {
        body: { name },
      });
      if (error) throw toProblem(error);
      return data;
    },
    onSuccess: (data) => {
      setOnce(data?.token ?? null);
      setOpen(false);
      toast.success("Token created");
      void qc.invalidateQueries({ queryKey: ["auth", "tokens"] });
    },
    onError: () => toast.error("Could not create token"),
  });
  const revoke = useMutation({
    mutationFn: async (id: string) => {
      const { error } = await api.DELETE("/api/v2/auth/tokens/{id}", {
        params: { path: { id } },
      });
      if (error) throw toProblem(error);
    },
    onSuccess: () => {
      toast.success("Token revoked");
      void qc.invalidateQueries({ queryKey: ["auth", "tokens"] });
    },
  });
  const grants = useQuery({
    queryKey: ["auth", "oauth-grants"],
    queryFn: async () => {
      const { data, error } = await api.GET("/api/v2/auth/oauth-grants");
      if (error) throw toProblem(error);
      return asItems<{ id?: string; client_id?: string; client_name?: string }>(data);
    },
  });
  const revokeGrant = useMutation({
    mutationFn: async (id: string) => {
      const { error } = await api.DELETE("/api/v2/auth/oauth-grants/{id}", {
        params: { path: { id } },
      });
      if (error) throw toProblem(error);
    },
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: ["auth", "oauth-grants"] });
    },
  });
  const [open, setOpen] = useState(false);
  return (
    <div className="space-y-4">
      <PageHeader
        title="Personal access tokens"
        description="Bearer tokens for MCP and scripts. Shown once."
        actions={
          <Button type="button" onClick={() => setOpen(true)}>
            New token
          </Button>
        }
      />
      {once ? (
        <div className="rounded border border-amber-300 bg-amber-50 p-3 text-sm">
          <p>{t("patOnce")}</p>
          <code className="mt-2 block break-all">{once}</code>
        </div>
      ) : null}
      <QueryTable
        query={list}
        empty={t("empty")}
        rowKey={(tok) => tok.id}
        columns={[
          { key: "n", header: "Name", cell: (tok) => tok.name ?? "—" },
          { key: "p", header: "Prefix", cell: (tok) => <code className="text-xs">{tok.prefix}</code> },
          {
            key: "r",
            header: "",
            cell: (tok) => <ConfirmDelete label="Revoke" onConfirm={() => revoke.mutate(tok.id)} />,
          },
        ]}
      />
      <h2 className="pt-4 text-lg font-semibold">Connected apps</h2>
      <QueryTable
        query={grants}
        empty={t("empty")}
        rowKey={(g) => g.id ?? ""}
        columns={[
          { key: "c", header: "Client", cell: (g) => g.client_name ?? "—" },
          { key: "id", header: "ID", cell: (g) => <code className="text-xs">{g.client_id}</code> },
          {
            key: "r",
            header: "",
            cell: (g) => (
              <ConfirmDelete label="Revoke" onConfirm={() => revokeGrant.mutate(g.id ?? "")} />
            ),
          },
        ]}
      />
      <RecordDialog open={open} onOpenChange={setOpen} title="New personal access token">
        <form
          className="grid gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            create.mutate();
          }}
        >
          <div>
            <Label htmlFor="tok-name">Name</Label>
            <Input id="tok-name" value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <Button type="submit" disabled={create.isPending}>
            {t("create")}
          </Button>
        </form>
      </RecordDialog>
    </div>
  );
}
