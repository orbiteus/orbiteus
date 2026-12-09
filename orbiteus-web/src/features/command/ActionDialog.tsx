import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RecordPicker } from "@/features/command/RecordPicker";
import { apiFetch } from "@/lib/http";

export type ActionItem = {
  id: string;
  title?: string;
  description?: string;
  confirm?: boolean;
  input_schema?: Record<string, unknown>;
};

type PropSchema = {
  type?: string;
  title?: string;
  enum?: string[];
  format?: string;
  items?: { type?: string };
  "x-orbiteus-object"?: string;
};

function properties(schema: Record<string, unknown> | undefined): [string, PropSchema][] {
  const props = schema?.properties;
  if (!props || typeof props !== "object") return [];
  return Object.entries(props as Record<string, PropSchema>);
}

export function ActionDialog({
  action,
  onClose,
}: {
  action: ActionItem;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const fields = properties(action.input_schema);
  const [values, setValues] = useState<Record<string, string>>({});
  const [confirm, setConfirm] = useState<{ token: string; summary: string } | null>(null);
  const [result, setResult] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [pending, setPending] = useState(false);

  function input(): Record<string, unknown> {
    const out: Record<string, unknown> = {};
    for (const [k, spec] of fields) {
      const raw = values[k] ?? "";
      if (raw === "") continue;
      if (spec.type === "number" || spec.type === "integer") {
        out[k] = Number(raw);
      } else if (spec.type === "boolean") {
        out[k] = raw === "true";
      } else if (spec.type === "array" && spec.items?.type === "string") {
        out[k] = raw
          .split("\n")
          .map((s) => s.trim())
          .filter(Boolean);
      } else {
        out[k] = raw;
      }
    }
    return out;
  }

  async function invoke(confirmToken?: string) {
    setPending(true);
    setErr(null);
    try {
      const r = await apiFetch(`/api/v2/actions/${encodeURIComponent(action.id)}`, {
        method: "POST",
        body: JSON.stringify({
          input: input(),
          ...(confirmToken ? { confirm_token: confirmToken } : {}),
        }),
      });
      const body = (await r.json().catch(() => ({}))) as Record<string, unknown>;
      if (r.status === 409 && (body.confirm_token || body.code === "action.confirmation_required")) {
        setConfirm({
          token: String(body.confirm_token ?? ""),
          summary: String(body.summary ?? body.detail ?? t("cmdk.confirm")),
        });
        return;
      }
      if (!r.ok) {
        setErr(String(body.detail ?? body.title ?? t("error")));
        return;
      }
      setConfirm(null);
      setResult(JSON.stringify(body, null, 2));
    } finally {
      setPending(false);
    }
  }

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent aria-describedby={undefined}>
        <DialogTitle>{action.title ?? action.id}</DialogTitle>
        {action.description ? <p className="mt-1 text-sm text-zinc-500">{action.description}</p> : null}
        <form
          className="mt-4 space-y-3"
          onSubmit={(e) => {
            e.preventDefault();
            void invoke(confirm?.token);
          }}
        >
          {fields.map(([k, spec]) => (
            <div key={k}>
              <Label htmlFor={`act-${k}`}>{spec.title ?? k}</Label>
              {spec["x-orbiteus-object"] ? (
                <RecordPicker
                  id={`act-${k}`}
                  object={spec["x-orbiteus-object"]}
                  value={values[k] ?? ""}
                  onChange={(id) => setValues((v) => ({ ...v, [k]: id }))}
                />
              ) : spec.enum ? (
                <select
                  id={`act-${k}`}
                  className="mt-1 w-full rounded-md border border-zinc-200 px-2 py-1.5 text-sm"
                  value={values[k] ?? ""}
                  onChange={(e) => setValues((v) => ({ ...v, [k]: e.target.value }))}
                >
                  <option value="">—</option>
                  {spec.enum.map((opt) => (
                    <option key={opt} value={opt}>
                      {opt}
                    </option>
                  ))}
                </select>
              ) : spec.type === "boolean" ? (
                <select
                  id={`act-${k}`}
                  className="mt-1 w-full rounded-md border border-zinc-200 px-2 py-1.5 text-sm"
                  value={values[k] ?? ""}
                  onChange={(e) => setValues((v) => ({ ...v, [k]: e.target.value }))}
                >
                  <option value="">—</option>
                  <option value="true">true</option>
                  <option value="false">false</option>
                </select>
              ) : spec.type === "array" ? (
                <textarea
                  id={`act-${k}`}
                  className="mt-1 min-h-20 w-full rounded-md border border-zinc-200 px-2 py-1.5 text-sm"
                  value={values[k] ?? ""}
                  onChange={(e) => setValues((v) => ({ ...v, [k]: e.target.value }))}
                />
              ) : (
                <Input
                  id={`act-${k}`}
                  type={spec.format === "date" ? "date" : spec.type === "number" || spec.type === "integer" ? "number" : "text"}
                  value={values[k] ?? ""}
                  onChange={(e) => setValues((v) => ({ ...v, [k]: e.target.value }))}
                />
              )}
            </div>
          ))}
          {confirm ? <p className="text-sm text-amber-800">{confirm.summary}</p> : null}
          {err ? (
            <p role="alert" className="text-sm text-red-600">
              {err}
            </p>
          ) : null}
          {result ? (
            <pre className="max-h-48 overflow-auto rounded border border-zinc-200 bg-zinc-50 p-2 text-xs">{result}</pre>
          ) : null}
          <div className="flex gap-2">
            <Button type="submit" disabled={pending}>
              {confirm ? t("cmdk.confirm") : t("cmdk.run")}
            </Button>
            <Button type="button" variant="outline" onClick={onClose}>
              {t("cancel")}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
