import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate, useParams } from "react-router";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { RecordFormShell } from "@/components/admin/RecordFormShell";
import { SharePanel } from "@/features/admin/SharePanel";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { matchesQuery } from "@/lib/filter";
import { apiFetch } from "@/lib/http";
import { asItems, asRecord } from "@/lib/json";

export type Company = {
  id: string;
  name?: string;
  tax_id?: string;
  country?: string;
  currency?: string;
  email?: string;
  city?: string;
  follow_up?: boolean;
  follow_up_note?: string;
  active?: boolean;
};

const emptyForm = (): Omit<Company, "id"> => ({
  name: "",
  tax_id: "",
  country: "",
  currency: "PLN",
  email: "",
  city: "",
  follow_up: false,
  follow_up_note: "",
});

export function CompaniesPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const nav = useNavigate();
  const [qtext, setQtext] = useState("");

  const q = useQuery({
    queryKey: ["base", "company", "list"],
    queryFn: async () => {
      const r = await apiFetch("/api/v2/objects/base/company");
      if (r.status === 404) return [] as Company[];
      if (!r.ok) throw new Error(t("ui.couldNotLoad"));
      return asItems<Company>(await r.json());
    },
  });

  const rows = useMemo(
    () =>
      (q.data ?? []).filter((r) => matchesQuery([r.name, r.tax_id, r.country, r.city, r.email], qtext)),
    [q.data, qtext],
  );

  const remove = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/objects/base/company/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => {
      toast.success(t("ui.deleted"));
      void qc.invalidateQueries({ queryKey: ["base", "company", "list"] });
    },
    onError: () => toast.error(t("ui.couldNotDelete")),
  });

  return (
    <div>
      <PageHeader title={t("dash.companies")} />
      <WorkplaceToolbar
        query={qtext}
        onQuery={setQtext}
        placeholder={t("ui.search")}
        count={q.isLoading ? undefined : rows.length}
      >
        <Button asChild>
          <Link to="/admin/companies/new">
            <Plus className="h-4 w-4" />
            {t("ui.new")}
          </Link>
        </Button>
      </WorkplaceToolbar>
      <QueryTable
        query={q}
        rows={rows}
        empty={t("empty")}
        rowKey={(r) => r.id}
        onRowClick={(r) => nav(`/admin/companies/${r.id}`)}
        columns={[
          { key: "name", header: t("ui.name"), cell: (r) => <span className="font-medium">{r.name ?? "—"}</span> },
          { key: "tax", header: t("ui.vat"), cell: (r) => r.tax_id ?? "—" },
          { key: "city", header: t("ui.city"), cell: (r) => r.city ?? "—" },
          { key: "cc", header: t("ui.country"), cell: (r) => r.country ?? "—" },
          { key: "email", header: t("ui.email"), cell: (r) => r.email ?? "—" },
          {
            key: "fu",
            header: t("ui.followUp"),
            cell: (r) => (r.follow_up ? t("ui.active") : "—"),
          },
          {
            key: "del",
            header: "",
            className: "w-16",
            cell: (r) => <ConfirmDelete onConfirm={() => remove.mutate(r.id)} />,
          },
        ]}
      />
    </div>
  );
}

export function CompanyFormPage() {
  const { t } = useTranslation();
  const { id } = useParams();
  const isNew = !id || id === "new";
  const nav = useNavigate();
  const qc = useQueryClient();
  const [form, setForm] = useState(emptyForm());

  const loaded = useQuery({
    queryKey: ["base", "company", id],
    enabled: !isNew,
    queryFn: async () => {
      const r = await apiFetch(`/api/v2/objects/base/company/${id}`);
      if (!r.ok) throw new Error(t("ui.couldNotLoad"));
      return asRecord(await r.json()) as Company;
    },
  });

  useEffect(() => {
    if (!loaded.data) return;
    setForm({
      name: loaded.data.name ?? "",
      tax_id: loaded.data.tax_id ?? "",
      country: loaded.data.country ?? "",
      currency: loaded.data.currency ?? "PLN",
      email: loaded.data.email ?? "",
      city: loaded.data.city ?? "",
      follow_up: loaded.data.follow_up === true,
      follow_up_note: loaded.data.follow_up_note ?? "",
    });
  }, [loaded.data]);

  const body = () => ({
    name: form.name,
    tax_id: form.tax_id || null,
    country: form.country || null,
    currency: form.currency || null,
    email: form.email || null,
    city: form.city || null,
    follow_up: form.follow_up === true,
    follow_up_note: form.follow_up_note || null,
  });

  const save = useMutation({
    mutationFn: async () => {
      if (!isNew && id) {
        const r = await apiFetch(`/api/v2/objects/base/company/${id}`, {
          method: "PATCH",
          body: JSON.stringify(body()),
        });
        if (!r.ok) throw new Error("patch failed");
        return;
      }
      const r = await apiFetch("/api/v2/objects/base/company", {
        method: "POST",
        body: JSON.stringify(body()),
      });
      if (!r.ok) throw new Error("create failed");
    },
    onSuccess: () => {
      toast.success(t("ui.saved"));
      void qc.invalidateQueries({ queryKey: ["base", "company"] });
      nav("/admin/companies");
    },
    onError: () => toast.error(t("ui.couldNotSave")),
  });

  const remove = useMutation({
    mutationFn: async () => {
      if (!id) return;
      const r = await apiFetch(`/api/v2/objects/base/company/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => {
      toast.success(t("ui.deleted"));
      void qc.invalidateQueries({ queryKey: ["base", "company"] });
      nav("/admin/companies");
    },
    onError: () => toast.error(t("ui.couldNotDelete")),
  });

  return (
    <RecordFormShell
      title={isNew ? t("ui.createRecord", { label: t("dash.companies") }) : t("ui.editRecord", { label: t("dash.companies") })}
      backHref="/admin/companies"
    >
      <form
        className="grid gap-4 sm:grid-cols-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (form.name?.trim()) save.mutate();
        }}
      >
        <div className="sm:col-span-2">
          <Label htmlFor="co-name">{t("ui.name")}</Label>
          <Input
            id="co-name"
            value={form.name ?? ""}
            onChange={(e) => setForm({ ...form, name: e.target.value })}
            required
          />
        </div>
        <div>
          <Label htmlFor="co-tax">{t("ui.vat")}</Label>
          <Input
            id="co-tax"
            value={form.tax_id ?? ""}
            onChange={(e) => setForm({ ...form, tax_id: e.target.value })}
          />
        </div>
        <div>
          <Label htmlFor="co-city">{t("ui.city")}</Label>
          <Input
            id="co-city"
            value={form.city ?? ""}
            onChange={(e) => setForm({ ...form, city: e.target.value })}
          />
        </div>
        <div>
          <Label htmlFor="co-cc">{t("ui.country")}</Label>
          <Input
            id="co-cc"
            maxLength={2}
            value={form.country ?? ""}
            onChange={(e) => setForm({ ...form, country: e.target.value.toUpperCase() })}
          />
        </div>
        <div>
          <Label htmlFor="co-cur">{t("ui.currency")}</Label>
          <Input
            id="co-cur"
            maxLength={3}
            value={form.currency ?? ""}
            onChange={(e) => setForm({ ...form, currency: e.target.value.toUpperCase() })}
          />
        </div>
        <div className="sm:col-span-2">
          <Label htmlFor="co-email">{t("ui.email")}</Label>
          <Input
            id="co-email"
            type="email"
            value={form.email ?? ""}
            onChange={(e) => setForm({ ...form, email: e.target.value })}
          />
        </div>
        <label className="flex items-center gap-2 text-sm sm:col-span-2">
          <input
            type="checkbox"
            checked={form.follow_up === true}
            onChange={(e) => setForm({ ...form, follow_up: e.target.checked })}
          />
          {t("ui.followUp")}
        </label>
        <div className="sm:col-span-2">
          <Label htmlFor="co-note">{t("ui.followUpNote")}</Label>
          <Input
            id="co-note"
            value={form.follow_up_note ?? ""}
            onChange={(e) => setForm({ ...form, follow_up_note: e.target.value })}
          />
        </div>
        <div className="flex flex-wrap gap-2 sm:col-span-2">
          <Button type="submit" disabled={!form.name?.trim() || save.isPending}>
            {t("save")}
          </Button>
          {!isNew ? <ConfirmDelete onConfirm={() => remove.mutate()} /> : null}
        </div>
        {!isNew && id ? <SharePanel object="base.company" recordId={id} /> : null}
      </form>
    </RecordFormShell>
  );
}
