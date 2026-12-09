import { useMutation, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";
import { CONFLICT_MESSAGE } from "@/lib/problem";

export type UserRow = {
  id: string;
  email: string;
  name: string;
  etag?: string;
  active?: boolean;
  language?: string;
  timezone?: string;
  roles?: string[];
  companies?: string[];
  totp_enabled?: boolean;
  is_superadmin?: boolean;
  last_login_at?: string | null;
};

type Role = { code: string; title: string };

export function UserEditForm({
  user,
  onSaved,
}: {
  user: UserRow;
  onSaved?: () => void;
}) {
  const { t } = useTranslation();
  const [name, setName] = useState(user.name);
  const [language, setLanguage] = useState(user.language ?? "en");
  const [timezone, setTimezone] = useState(user.timezone ?? "UTC");
  const [active, setActive] = useState(user.active !== false);
  const [password, setPassword] = useState("");
  const [roles, setRoles] = useState<string[]>(user.roles ?? []);
  const [companies, setCompanies] = useState<string[]>(user.companies ?? []);
  const [conflict, setConflict] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const companyCatalog = useQuery({
    queryKey: ["base", "company", "list"],
    queryFn: async () => asItems<{ id: string; name?: string }>(await (await apiFetch("/api/v2/objects/base/company")).json()),
  });

  const roleCatalog = useQuery({
    queryKey: ["admin", "roles"],
    queryFn: async () => asItems<Role>(await (await apiFetch("/api/v2/admin/roles")).json()),
  });

  const saveRoles = useMutation({
    mutationFn: async () => {
      const r = await apiFetch(`/api/v2/admin/users/${user.id}/roles`, {
        method: "PUT",
        body: JSON.stringify({ roles }),
      });
      if (!r.ok) throw new Error("roles");
    },
  });

  async function save() {
    setConflict(false);
    setErr(null);
    try {
      const r = await apiFetch(`/api/v2/admin/users/${user.id}`, {
        method: "PATCH",
        headers: user.etag ? { "If-Match": user.etag } : undefined,
        body: JSON.stringify({
          name,
          language,
          timezone,
          active,
          ...(password.length >= 12 ? { password } : {}),
        }),
      });
      if (r.status === 412) {
        setConflict(true);
        return;
      }
      if (!r.ok) {
        setErr(t("error"));
        return;
      }
      await saveRoles.mutateAsync();
      const cr = await apiFetch(`/api/v2/admin/users/${user.id}/companies`, {
        method: "PUT",
        body: JSON.stringify({ companies }),
      });
      if (!cr.ok) throw new Error("companies");
      setPassword("");
      toast.success(t("ui.saved"));
      onSaved?.();
    } catch {
      setErr(t("error"));
    }
  }

  async function deactivate() {
    setConflict(false);
    setErr(null);
    try {
      const r = await apiFetch(`/api/v2/admin/users/${user.id}`, {
        method: "PATCH",
        headers: user.etag ? { "If-Match": user.etag } : undefined,
        body: JSON.stringify({ active: false }),
      });
      if (r.status === 412) {
        setConflict(true);
        return;
      }
      if (!r.ok) {
        setErr(t("error"));
        return;
      }
      setActive(false);
      toast.success(t("ui.saved"));
      onSaved?.();
    } catch {
      setErr(t("error"));
    }
  }

  return (
    <div className="flex flex-col gap-6">
      <section className="grid gap-3 sm:grid-cols-2">
        <h2 className="text-sm font-semibold sm:col-span-2">{t("ui.preferences")}</h2>
        <div>
          <Label htmlFor="user-lang">{t("ui.language")}</Label>
          <Input id="user-lang" value={language} onChange={(e) => setLanguage(e.target.value)} />
        </div>
        <div>
          <Label htmlFor="user-tz">{t("ui.timezone")}</Label>
          <Input id="user-tz" value={timezone} onChange={(e) => setTimezone(e.target.value)} />
        </div>
      </section>
      <section className="grid gap-3 sm:grid-cols-2">
        <h2 className="text-sm font-semibold sm:col-span-2">{t("ui.account")}</h2>
        <div className="sm:col-span-2">
          <Label htmlFor="user-email">{t("ui.email")}</Label>
          <Input id="user-email" value={user.email} readOnly />
        </div>
        <div className="sm:col-span-2">
          <Label htmlFor="user-name">{t("ui.name")}</Label>
          <Input id="user-name" value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <div className="sm:col-span-2">
          <Label htmlFor="user-pass">{t("ui.password")}</Label>
          <Input
            id="user-pass"
            type="password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
        </div>
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" checked={active} onChange={(e) => setActive(e.target.checked)} />
          {t("ui.active")}
        </label>
        <p className="text-xs text-zinc-500">
          {user.is_superadmin ? `${t("ui.superadmin")} · ` : ""}
          {t("ui.lastLogin", { when: user.last_login_at ?? t("ui.never") })}
        </p>
      </section>
      <fieldset className="space-y-1">
        <legend className="text-sm font-semibold">{t("ui.access")}</legend>
        {(roleCatalog.data ?? []).map((r) => (
          <label key={r.code} className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={roles.includes(r.code)}
              onChange={(e) =>
                setRoles((cur) =>
                  e.target.checked ? [...cur, r.code] : cur.filter((x) => x !== r.code),
                )
              }
            />
            {r.title} <code className="text-xs text-zinc-500">{r.code}</code>
          </label>
        ))}
      </fieldset>
      <fieldset className="space-y-1">
        <legend className="text-sm font-semibold">{t("dash.companies")}</legend>
        {(companyCatalog.data ?? []).map((c) => (
          <label key={c.id} className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={companies.includes(c.id)}
              onChange={(e) =>
                setCompanies((cur) =>
                  e.target.checked ? [...cur, c.id] : cur.filter((x) => x !== c.id),
                )
              }
            />
            {c.name ?? c.id}
          </label>
        ))}
      </fieldset>
      {conflict ? (
        <p role="alert" className="text-sm text-amber-700">
          {CONFLICT_MESSAGE}
        </p>
      ) : null}
      {err ? (
        <p role="alert" className="text-sm text-red-600">
          {err}
        </p>
      ) : null}
      <section className="space-y-1">
        <h2 className="text-sm font-semibold">{t("ui.security")}</h2>
        <p className="text-sm text-zinc-600">{user.totp_enabled ? t("ui.totpOn") : t("ui.totpOff")}</p>
      </section>
      <div className="flex gap-2">
        <Button type="button" onClick={() => void save()}>
          {t("save")}
        </Button>
        <Button type="button" variant="destructive" disabled={active === false} onClick={() => void deactivate()}>
          {t("ui.deactivate")}
        </Button>
        {conflict ? (
          <Button type="button" variant="outline" onClick={() => onSaved?.()}>
            {t("reload")}
          </Button>
        ) : null}
      </div>
    </div>
  );
}
