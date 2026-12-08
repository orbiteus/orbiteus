import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { StatusBadge } from "@/components/admin/StatusBadge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { UserEditForm, type UserRow } from "@/features/admin/UserEditForm";
import { api } from "@/lib/api";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";
import { formatWhen } from "@/lib/format";
import { toProblem } from "@/lib/problem";

type FullUser = UserRow & {
  active?: boolean;
  is_superadmin?: boolean;
  roles?: string[];
  last_login_at?: string | null;
};

export function UsersPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [selected, setSelected] = useState<FullUser | null>(null);
  const [email, setEmail] = useState("");
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");

  const q = useQuery({
    queryKey: ["kernel", "user", "list"],
    queryFn: async () => {
      const { data, error } = await api.GET("/api/v2/admin/users");
      if (error) throw toProblem(error);
      return asItems<FullUser>(data);
    },
  });

  const create = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/admin/users", {
        method: "POST",
        body: JSON.stringify({ email, name, password }),
      });
      if (!r.ok) throw new Error(await r.text());
    },
    onSuccess: () => {
      setEmail("");
      setName("");
      setPassword("");
      toast.success("User created");
      void qc.invalidateQueries({ queryKey: ["kernel", "user", "list"] });
    },
    onError: () => toast.error("Could not create user"),
  });

  return (
    <div className="space-y-6">
      <PageHeader title={t("dash.users")} description="Tenant users, roles, last login." />
      <Card className="max-w-xl space-y-3">
        <div className="grid gap-3 sm:grid-cols-2">
          <div>
            <Label htmlFor="nu-email">Email</Label>
            <Input id="nu-email" type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
          </div>
          <div>
            <Label htmlFor="nu-name">Name</Label>
            <Input id="nu-name" value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div className="sm:col-span-2">
            <Label htmlFor="nu-pass">Password (≥ 12)</Label>
            <Input
              id="nu-pass"
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
            />
          </div>
        </div>
        {create.isError ? (
          <p role="alert" className="text-sm text-red-600">
            Could not create user
          </p>
        ) : null}
        <Button type="button" onClick={() => create.mutate()} disabled={password.length < 12 || create.isPending}>
          {t("create")}
        </Button>
      </Card>
      <div className="grid gap-8 lg:grid-cols-2">
        <QueryTable
          query={q}
          empty={t("empty")}
          rowKey={(r) => r.id}
          columns={[
            {
              key: "email",
              header: "Email",
              cell: (r) => (
                <button className="underline" type="button" onClick={() => setSelected(r)}>
                  {r.email}
                </button>
              ),
            },
            { key: "name", header: "Name", cell: (r) => r.name },
            { key: "roles", header: "Roles", cell: (r) => (r.roles ?? []).join(", ") || "—" },
            { key: "login", header: "Last login", cell: (r) => formatWhen(r.last_login_at) },
            {
              key: "on",
              header: "Active",
              cell: (r) => (
                <StatusBadge status={r.active === false ? "disabled" : "ok"} label={r.active === false ? "Inactive" : "Active"} />
              ),
            },
            {
              key: "adm",
              header: "Admin",
              cell: (r) =>
                r.is_superadmin ? <StatusBadge status="ok" label="Superadmin" /> : "—",
            },
          ]}
        />
        {selected ? (
          <UserEditForm
            key={selected.id + (selected.etag ?? "")}
            user={selected}
            onSaved={() => {
              void q.refetch().then((r) => {
                const next = r.data?.find((u) => u.id === selected.id);
                setSelected(next ?? null);
              });
            }}
          />
        ) : null}
      </div>
    </div>
  );
}
