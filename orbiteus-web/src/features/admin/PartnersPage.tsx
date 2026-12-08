import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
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

export function PartnersPage() {
  const qc = useQueryClient();
  const [name, setName] = useState("");
  const [kind, setKind] = useState("organization");
  const [email, setEmail] = useState("");
  const [phone, setPhone] = useState("");
  const [taxId, setTaxId] = useState("");
  const [selected, setSelected] = useState<Partner | null>(null);

  const q = useQuery({
    queryKey: ["base", "partner", "list"],
    queryFn: async () => {
      const r = await apiFetch("/api/v2/objects/base/partner");
      if (r.status === 404) return [] as Partner[];
      if (!r.ok) throw new Error("Could not load partners");
      return asItems<Partner>(await r.json());
    },
  });

  const create = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/objects/base/partner", {
        method: "POST",
        body: JSON.stringify({
          name,
          kind,
          email: email || undefined,
          phone: phone || undefined,
          tax_id: taxId || undefined,
        }),
      });
      if (!r.ok) throw new Error("create failed");
      return r.json() as Promise<Partner>;
    },
    onSuccess: (row) => {
      setName("");
      setEmail("");
      setPhone("");
      setTaxId("");
      toast.success("Partner created");
      setSelected(row);
      void qc.invalidateQueries({ queryKey: ["base", "partner", "list"] });
    },
    onError: () => toast.error("Could not create partner"),
  });

  const save = useMutation({
    mutationFn: async () => {
      if (!selected) return;
      const r = await apiFetch(`/api/v2/objects/base/partner/${selected.id}`, {
        method: "PATCH",
        body: JSON.stringify({
          name: selected.name,
          kind: selected.kind,
          email: selected.email || null,
          phone: selected.phone || null,
          tax_id: selected.tax_id || null,
        }),
      });
      if (!r.ok) throw new Error("patch failed");
    },
    onSuccess: () => {
      toast.success("Partner saved");
      void qc.invalidateQueries({ queryKey: ["base", "partner", "list"] });
    },
    onError: () => toast.error("Could not save partner"),
  });

  const remove = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/objects/base/partner/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: (_, id) => {
      if (selected?.id === id) setSelected(null);
      toast.success("Partner deleted");
      void qc.invalidateQueries({ queryKey: ["base", "partner", "list"] });
    },
    onError: () => toast.error("Could not delete partner"),
  });

  return (
    <div className="space-y-6">
      <PageHeader
        title="Partners"
        description="Organisations and people the company works with (base.partner)."
      />
      <Card className="max-w-xl space-y-3">
        <p className="text-sm font-medium">Create</p>
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="sm:col-span-2">
            <Label htmlFor="pa-name">Name</Label>
            <Input id="pa-name" value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div>
            <Label htmlFor="pa-kind">Kind</Label>
            <select
              id="pa-kind"
              className="mt-1 h-9 w-full rounded-md border border-zinc-200 px-2 text-sm"
              value={kind}
              onChange={(e) => setKind(e.target.value)}
            >
              <option value="organization">Organization</option>
              <option value="person">Person</option>
            </select>
          </div>
          <div>
            <Label htmlFor="pa-tax">Tax ID</Label>
            <Input id="pa-tax" value={taxId} onChange={(e) => setTaxId(e.target.value)} />
          </div>
          <div>
            <Label htmlFor="pa-email">Email</Label>
            <Input id="pa-email" value={email} onChange={(e) => setEmail(e.target.value)} />
          </div>
          <div>
            <Label htmlFor="pa-phone">Phone</Label>
            <Input id="pa-phone" value={phone} onChange={(e) => setPhone(e.target.value)} />
          </div>
        </div>
        {create.isError ? (
          <p role="alert" className="text-sm text-red-600">
            Could not create partner
          </p>
        ) : null}
        <Button type="button" disabled={!name.trim() || create.isPending} onClick={() => create.mutate()}>
          Create
        </Button>
      </Card>
      <div className="grid gap-8 lg:grid-cols-2">
        <QueryTable
          query={q}
          empty="No partners."
          rowKey={(r) => r.id}
          columns={[
            {
              key: "name",
              header: "Name",
              cell: (r) => (
                <button className="underline" type="button" onClick={() => setSelected(r)}>
                  {r.name ?? "—"}
                </button>
              ),
            },
            { key: "kind", header: "Kind", cell: (r) => r.kind ?? "—" },
            { key: "email", header: "Email", cell: (r) => r.email ?? "—" },
            { key: "phone", header: "Phone", cell: (r) => r.phone ?? "—" },
            {
              key: "del",
              header: "",
              cell: (r) => <ConfirmDelete onConfirm={() => remove.mutate(r.id)} />,
            },
          ]}
        />
        {selected ? (
          <Card className="space-y-3">
            <p className="text-sm font-medium">Edit partner</p>
            <Label htmlFor="ep-name">Name</Label>
            <Input
              id="ep-name"
              value={selected.name ?? ""}
              onChange={(e) => setSelected({ ...selected, name: e.target.value })}
            />
            <Label htmlFor="ep-kind">Kind</Label>
            <select
              id="ep-kind"
              className="h-9 w-full rounded-md border border-zinc-200 px-2 text-sm"
              value={selected.kind ?? "organization"}
              onChange={(e) => setSelected({ ...selected, kind: e.target.value })}
            >
              <option value="organization">Organization</option>
              <option value="person">Person</option>
            </select>
            <Label htmlFor="ep-email">Email</Label>
            <Input
              id="ep-email"
              value={selected.email ?? ""}
              onChange={(e) => setSelected({ ...selected, email: e.target.value })}
            />
            <Label htmlFor="ep-phone">Phone</Label>
            <Input
              id="ep-phone"
              value={selected.phone ?? ""}
              onChange={(e) => setSelected({ ...selected, phone: e.target.value })}
            />
            <Label htmlFor="ep-tax">Tax ID</Label>
            <Input
              id="ep-tax"
              value={selected.tax_id ?? ""}
              onChange={(e) => setSelected({ ...selected, tax_id: e.target.value })}
            />
            {save.isError ? (
              <p role="alert" className="text-sm text-red-600">
                Could not save partner
              </p>
            ) : null}
            <div className="flex gap-2">
              <Button type="button" disabled={save.isPending} onClick={() => save.mutate()}>
                Save
              </Button>
              <ConfirmDelete onConfirm={() => remove.mutate(selected.id)} />
            </div>
          </Card>
        ) : null}
      </div>
    </div>
  );
}
