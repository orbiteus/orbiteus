import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { RecordDialog } from "@/components/admin/RecordDialog";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { matchesQuery } from "@/lib/filter";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Partner = {
  id: string;
  name?: string;
  kind?: string;
  email?: string;
  phone?: string;
  tax_id?: string;
};

const emptyForm = (): Omit<Partner, "id"> => ({
  name: "",
  kind: "organization",
  email: "",
  phone: "",
  tax_id: "",
});

export function PartnersPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [qtext, setQtext] = useState("");
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<Partner | null>(null);
  const [form, setForm] = useState(emptyForm());

  const q = useQuery({
    queryKey: ["base", "partner", "list"],
    queryFn: async () => {
      const r = await apiFetch("/api/v2/objects/base/partner");
      if (r.status === 404) return [] as Partner[];
      if (!r.ok) throw new Error("Could not load partners");
      return asItems<Partner>(await r.json());
    },
  });

  const rows = useMemo(
    () => (q.data ?? []).filter((r) => matchesQuery([r.name, r.email, r.phone, r.tax_id, r.kind], qtext)),
    [q.data, qtext],
  );

  function openCreate() {
    setEditing(null);
    setForm(emptyForm());
    setOpen(true);
  }

  function openEdit(row: Partner) {
    setEditing(row);
    setForm({
      name: row.name ?? "",
      kind: row.kind ?? "organization",
      email: row.email ?? "",
      phone: row.phone ?? "",
      tax_id: row.tax_id ?? "",
    });
    setOpen(true);
  }

  const payload = () => ({
    name: form.name,
    kind: form.kind,
    email: form.email || null,
    phone: form.phone || null,
    tax_id: form.tax_id || null,
  });

  const save = useMutation({
    mutationFn: async () => {
      if (editing) {
        const r = await apiFetch(`/api/v2/objects/base/partner/${editing.id}`, {
          method: "PATCH",
          body: JSON.stringify(payload()),
        });
        if (!r.ok) throw new Error("patch failed");
        return;
      }
      const r = await apiFetch("/api/v2/objects/base/partner", {
        method: "POST",
        body: JSON.stringify(payload()),
      });
      if (!r.ok) throw new Error("create failed");
    },
    onSuccess: () => {
      toast.success(editing ? "Partner saved" : "Partner created");
      setOpen(false);
      void qc.invalidateQueries({ queryKey: ["base", "partner", "list"] });
    },
    onError: () => toast.error("Could not save partner"),
  });

  const remove = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/objects/base/partner/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => {
      toast.success("Partner deleted");
      setOpen(false);
      void qc.invalidateQueries({ queryKey: ["base", "partner", "list"] });
    },
    onError: () => toast.error("Could not delete partner"),
  });

  return (
    <div>
      <PageHeader
        title={t("nav.partners")}
        description="Organisations and people this tenant works with."
        actions={
          <Button type="button" onClick={openCreate}>
            New partner
          </Button>
        }
      />
      <WorkplaceToolbar query={qtext} onQuery={setQtext} placeholder="Search name, email, tax ID…" />
      <QueryTable
        query={q}
        rows={rows}
        empty="No partners yet."
        rowKey={(r) => r.id}
        onRowClick={openEdit}
        columns={[
          { key: "name", header: "Name", cell: (r) => <span className="font-medium">{r.name ?? "—"}</span> },
          { key: "kind", header: "Kind", cell: (r) => r.kind ?? "—" },
          { key: "email", header: "Email", cell: (r) => r.email ?? "—" },
          { key: "phone", header: "Phone", cell: (r) => r.phone ?? "—" },
          { key: "tax", header: "Tax ID", cell: (r) => r.tax_id ?? "—" },
          {
            key: "del",
            header: "",
            className: "w-24",
            cell: (r) => <ConfirmDelete onConfirm={() => remove.mutate(r.id)} />,
          },
        ]}
      />
      <RecordDialog
        open={open}
        onOpenChange={setOpen}
        title={editing ? "Edit partner" : "New partner"}
      >
        <form
          className="grid gap-3 sm:grid-cols-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (form.name?.trim()) save.mutate();
          }}
        >
          <div className="sm:col-span-2">
            <Label htmlFor="p-name">Name</Label>
            <Input
              id="p-name"
              value={form.name ?? ""}
              onChange={(e) => setForm({ ...form, name: e.target.value })}
              required
            />
          </div>
          <div>
            <Label htmlFor="p-kind">Kind</Label>
            <select
              id="p-kind"
              className="mt-1 h-9 w-full rounded-md border border-zinc-200 px-2 text-sm"
              value={form.kind ?? "organization"}
              onChange={(e) => setForm({ ...form, kind: e.target.value })}
            >
              <option value="organization">Organization</option>
              <option value="person">Person</option>
            </select>
          </div>
          <div>
            <Label htmlFor="p-tax">Tax ID</Label>
            <Input
              id="p-tax"
              value={form.tax_id ?? ""}
              onChange={(e) => setForm({ ...form, tax_id: e.target.value })}
            />
          </div>
          <div>
            <Label htmlFor="p-email">Email</Label>
            <Input
              id="p-email"
              type="email"
              value={form.email ?? ""}
              onChange={(e) => setForm({ ...form, email: e.target.value })}
            />
          </div>
          <div>
            <Label htmlFor="p-phone">Phone</Label>
            <Input
              id="p-phone"
              value={form.phone ?? ""}
              onChange={(e) => setForm({ ...form, phone: e.target.value })}
            />
          </div>
          <div className="flex flex-wrap gap-2 sm:col-span-2">
            <Button type="submit" disabled={!form.name?.trim() || save.isPending}>
              {editing ? "Save" : "Create"}
            </Button>
            {editing ? <ConfirmDelete onConfirm={() => remove.mutate(editing.id)} /> : null}
          </div>
        </form>
      </RecordDialog>
    </div>
  );
}
