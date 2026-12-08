import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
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

type Company = {
  id: string;
  name?: string;
  tax_id?: string;
  country?: string;
  currency?: string;
};

export function CompaniesPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [name, setName] = useState("");
  const [taxId, setTaxId] = useState("");
  const [country, setCountry] = useState("PL");
  const [currency, setCurrency] = useState("PLN");
  const [selected, setSelected] = useState<Company | null>(null);

  const q = useQuery({
    queryKey: ["base", "company", "list"],
    queryFn: async () => {
      const r = await apiFetch("/api/v2/objects/base/company");
      if (r.status === 404) return [] as Company[];
      if (!r.ok) throw new Error("Could not load companies");
      return asItems<Company>(await r.json());
    },
  });

  const create = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/objects/base/company", {
        method: "POST",
        body: JSON.stringify({
          name,
          tax_id: taxId || undefined,
          country: country || undefined,
          currency: currency || undefined,
        }),
      });
      if (!r.ok) throw new Error("create failed");
      return r.json() as Promise<Company>;
    },
    onSuccess: (row) => {
      setName("");
      setTaxId("");
      toast.success("Company created");
      setSelected(row);
      void qc.invalidateQueries({ queryKey: ["base", "company", "list"] });
    },
    onError: () => toast.error("Could not create company"),
  });

  const save = useMutation({
    mutationFn: async () => {
      if (!selected) return;
      const r = await apiFetch(`/api/v2/objects/base/company/${selected.id}`, {
        method: "PATCH",
        body: JSON.stringify({
          name: selected.name,
          tax_id: selected.tax_id || null,
          country: selected.country || null,
          currency: selected.currency || null,
        }),
      });
      if (!r.ok) throw new Error("patch failed");
    },
    onSuccess: () => {
      toast.success("Company saved");
      void qc.invalidateQueries({ queryKey: ["base", "company", "list"] });
    },
    onError: () => toast.error("Could not save company"),
  });

  const remove = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/objects/base/company/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: (_, id) => {
      if (selected?.id === id) setSelected(null);
      toast.success("Company deleted");
      void qc.invalidateQueries({ queryKey: ["base", "company", "list"] });
    },
    onError: () => toast.error("Could not delete company"),
  });

  return (
    <div className="space-y-6">
      <PageHeader title={t("dash.companies")} description="Legal entities of this tenant (base.company)." />
      <Card className="max-w-xl space-y-3">
        <p className="text-sm font-medium">Create</p>
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="sm:col-span-2">
            <Label htmlFor="co-name">Name</Label>
            <Input id="co-name" value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div>
            <Label htmlFor="co-tax">Tax ID</Label>
            <Input id="co-tax" value={taxId} onChange={(e) => setTaxId(e.target.value)} />
          </div>
          <div>
            <Label htmlFor="co-cc">Country</Label>
            <Input id="co-cc" maxLength={2} value={country} onChange={(e) => setCountry(e.target.value)} />
          </div>
          <div>
            <Label htmlFor="co-cur">Currency</Label>
            <Input id="co-cur" maxLength={3} value={currency} onChange={(e) => setCurrency(e.target.value)} />
          </div>
        </div>
        {create.isError ? (
          <p role="alert" className="text-sm text-red-600">
            Could not create company
          </p>
        ) : null}
        <Button type="button" disabled={!name.trim() || create.isPending} onClick={() => create.mutate()}>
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
              key: "name",
              header: "Name",
              cell: (r) => (
                <button className="underline" type="button" onClick={() => setSelected(r)}>
                  {r.name ?? "—"}
                </button>
              ),
            },
            { key: "tax", header: "Tax ID", cell: (r) => r.tax_id ?? "—" },
            { key: "cc", header: "Country", cell: (r) => r.country ?? "—" },
            { key: "cur", header: "Currency", cell: (r) => r.currency ?? "—" },
            {
              key: "del",
              header: "",
              cell: (r) => <ConfirmDelete onConfirm={() => remove.mutate(r.id)} />,
            },
          ]}
        />
        {selected ? (
          <Card className="space-y-3">
            <p className="text-sm font-medium">Edit company</p>
            <Label htmlFor="ec-name">Name</Label>
            <Input
              id="ec-name"
              value={selected.name ?? ""}
              onChange={(e) => setSelected({ ...selected, name: e.target.value })}
            />
            <Label htmlFor="ec-tax">Tax ID</Label>
            <Input
              id="ec-tax"
              value={selected.tax_id ?? ""}
              onChange={(e) => setSelected({ ...selected, tax_id: e.target.value })}
            />
            <Label htmlFor="ec-cc">Country</Label>
            <Input
              id="ec-cc"
              maxLength={2}
              value={selected.country ?? ""}
              onChange={(e) => setSelected({ ...selected, country: e.target.value })}
            />
            <Label htmlFor="ec-cur">Currency</Label>
            <Input
              id="ec-cur"
              maxLength={3}
              value={selected.currency ?? ""}
              onChange={(e) => setSelected({ ...selected, currency: e.target.value })}
            />
            {save.isError ? (
              <p role="alert" className="text-sm text-red-600">
                Could not save company
              </p>
            ) : null}
            <div className="flex gap-2">
              <Button type="button" disabled={save.isPending} onClick={() => save.mutate()}>
                {t("save")}
              </Button>
              <ConfirmDelete onConfirm={() => remove.mutate(selected.id)} />
            </div>
          </Card>
        ) : null}
      </div>
    </div>
  );
}
