import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate, useParams } from "react-router";
import { toast } from "sonner";

import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { RecordFormShell } from "@/components/admin/RecordFormShell";
import { StatusBadge } from "@/components/admin/StatusBadge";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { UserEditForm, type UserRow } from "@/features/admin/UserEditForm";
import { api } from "@/lib/api";
import { matchesQuery } from "@/lib/filter";
import { formatWhen } from "@/lib/format";
import { apiFetch } from "@/lib/http";
import { asItems, asRecord } from "@/lib/json";
import { toProblem } from "@/lib/problem";

type FullUser = UserRow & {
  active?: boolean;
  is_superadmin?: boolean;
  roles?: string[];
  last_login_at?: string | null;
};

export function UsersPage() {
  const { t } = useTranslation();
  const nav = useNavigate();
  const [qtext, setQtext] = useState("");

  const q = useQuery({
    queryKey: ["kernel", "user", "list"],
    queryFn: async () => {
      const { data, error } = await api.GET("/api/v2/admin/users");
      if (error) throw toProblem(error);
      return asItems<FullUser>(data);
    },
  });

  const rows = useMemo(
    () =>
      (q.data ?? []).filter((r) => matchesQuery([r.email, r.name, (r.roles ?? []).join(" ")], qtext)),
    [q.data, qtext],
  );

  return (
    <div>
      <PageHeader title={t("dash.users")} />
      <WorkplaceToolbar
        query={qtext}
        onQuery={setQtext}
        placeholder="Search…"
        count={q.isLoading ? undefined : rows.length}
      >
        <Button asChild>
          <Link to="/admin/users/new">
            <Plus className="h-4 w-4" />
            New
          </Link>
        </Button>
      </WorkplaceToolbar>
      <QueryTable
        query={q}
        rows={rows}
        empty={t("empty")}
        rowKey={(r) => r.id}
        onRowClick={(r) => nav(`/admin/users/${r.id}`)}
        columns={[
          { key: "email", header: "Email", cell: (r) => <span className="font-medium">{r.email}</span> },
          { key: "name", header: "Name", cell: (r) => r.name },
          { key: "roles", header: "Roles", cell: (r) => (r.roles ?? []).join(", ") || "—" },
          { key: "login", header: "Last login", cell: (r) => formatWhen(r.last_login_at) },
          {
            key: "on",
            header: "Active",
            cell: (r) => (
              <StatusBadge
                status={r.active === false ? "disabled" : "ok"}
                label={r.active === false ? "Inactive" : "Active"}
              />
            ),
          },
        ]}
      />
    </div>
  );
}

export function UserFormPage() {
  const { t } = useTranslation();
  const { id } = useParams();
  const isNew = !id || id === "new";
  const nav = useNavigate();
  const qc = useQueryClient();
  const [email, setEmail] = useState("");
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");

  const loaded = useQuery({
    queryKey: ["kernel", "user", id],
    enabled: !isNew,
    queryFn: async () => {
      const r = await apiFetch(`/api/v2/admin/users/${id}`);
      if (!r.ok) throw new Error("Could not load user");
      return asRecord(await r.json()) as FullUser;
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
      toast.success("User created");
      void qc.invalidateQueries({ queryKey: ["kernel", "user"] });
      nav("/admin/users");
    },
    onError: () => toast.error("Could not create user"),
  });

  if (isNew) {
    return (
      <RecordFormShell title={t("pages.createUser")} backHref="/admin/users">
        <form
          className="grid max-w-xl gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            if (password.length >= 12) create.mutate();
          }}
        >
          <div>
            <Label htmlFor="nu-email">Email</Label>
            <Input id="nu-email" type="email" value={email} onChange={(e) => setEmail(e.target.value)} required />
          </div>
          <div>
            <Label htmlFor="nu-name">Name</Label>
            <Input id="nu-name" value={name} onChange={(e) => setName(e.target.value)} required />
          </div>
          <div>
            <Label htmlFor="nu-pass">Password</Label>
            <Input
              id="nu-pass"
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              required
            />
          </div>
          {create.isError ? (
            <p role="alert" className="text-sm text-red-600">
              Could not create user
            </p>
          ) : null}
          <Button type="submit" disabled={password.length < 12 || create.isPending}>
            {t("save")}
          </Button>
        </form>
      </RecordFormShell>
    );
  }

  if (loaded.isLoading) {
    return (
      <RecordFormShell title={t("pages.editUser")} backHref="/admin/users">
        <p className="text-sm text-zinc-500">{t("loading")}</p>
      </RecordFormShell>
    );
  }

  if (!loaded.data) {
    return (
      <RecordFormShell title={t("pages.editUser")} backHref="/admin/users">
        <p className="text-sm text-red-600">{t("error")}</p>
      </RecordFormShell>
    );
  }

  return (
    <RecordFormShell title={t("pages.editUser")} backHref="/admin/users">
      <UserEditForm
        key={loaded.data.id + (loaded.data.etag ?? "")}
        user={loaded.data}
        onSaved={() => {
          void loaded.refetch();
          void qc.invalidateQueries({ queryKey: ["kernel", "user"] });
        }}
      />
    </RecordFormShell>
  );
}
