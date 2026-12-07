import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { api } from "@/lib/api";
import { CONFLICT_MESSAGE, isConflict, toProblem } from "@/lib/problem";

export type UserRow = {
  id: string;
  email: string;
  name: string;
  etag?: string;
};

export function UserEditForm({
  user,
  onSaved,
}: {
  user: UserRow;
  onSaved?: () => void;
}) {
  const { t } = useTranslation();
  const [name, setName] = useState(user.name);
  const [conflict, setConflict] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  async function save() {
    setConflict(false);
    setErr(null);
    try {
      const { error, response } = await api.PATCH("/api/v2/admin/users/{id}", {
        params: { path: { id: user.id }, header: { "If-Match": user.etag ?? "" } },
        body: { name },
        headers: user.etag ? { "If-Match": user.etag } : undefined,
      });
      if (response?.status === 412 || (error && isConflict(toProblem(error)))) {
        setConflict(true);
        return;
      }
      if (error) {
        setErr(toProblem(error).detail ?? t("error"));
        return;
      }
      onSaved?.();
    } catch {
      setErr(t("error"));
    }
  }

  return (
    <form
      className="flex max-w-md flex-col gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <p className="text-sm text-zinc-500">{user.email}</p>
      <Label htmlFor="user-name">Name</Label>
      <Input id="user-name" value={name} onChange={(e) => setName(e.target.value)} />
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
      <div className="flex gap-2">
        <Button type="submit">{t("save")}</Button>
        {conflict ? (
          <Button type="button" variant="outline" onClick={() => onSaved?.()}>
            {t("reload")}
          </Button>
        ) : null}
      </div>
    </form>
  );
}
