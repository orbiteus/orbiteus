import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useParams } from "react-router";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { apiFetch } from "@/lib/http";
import { asItems, asRecord } from "@/lib/json";

type Comment = { id: string; author_name?: string; body?: string; created_at?: string };
type Attachment = { id: string; name?: string; size_bytes?: number };

export function ShareLandingPage() {
  const { t } = useTranslation();
  const { token } = useParams();
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    if (!token) return;
    void (async () => {
      const r = await apiFetch("/api/v2/portal/exchange", {
        method: "POST",
        body: JSON.stringify({ token }),
      });
      if (r.ok) window.location.replace("/portal");
      else setErr(t("portal.invalid"));
    })();
  }, [token, t]);
  return <p className="p-8">{err ?? t("portal.opening")}</p>;
}

export function PortalPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [comment, setComment] = useState("");
  const rec = useQuery({
    queryKey: ["portal", "record"],
    queryFn: async () => {
      const r = await apiFetch("/api/v2/portal/record");
      if (!r.ok) throw new Error("record");
      return asRecord(await r.json());
    },
  });
  const comments = useQuery({
    queryKey: ["portal", "comments"],
    queryFn: async () => asItems<Comment>(await (await apiFetch("/api/v2/portal/comments")).json()),
  });
  const files = useQuery({
    queryKey: ["portal", "attachments"],
    queryFn: async () => asItems<Attachment>(await (await apiFetch("/api/v2/portal/attachments")).json()),
  });
  const post = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/portal/comments", {
        method: "POST",
        body: JSON.stringify({ body: comment }),
      });
      if (!r.ok) throw new Error("comment");
    },
    onSuccess: () => {
      setComment("");
      void qc.invalidateQueries({ queryKey: ["portal", "comments"] });
    },
    onError: () => toast.error(t("error")),
  });
  const upload = useMutation({
    mutationFn: async (file: File) => {
      const body = new FormData();
      body.append("file", file);
      const r = await apiFetch("/api/v2/portal/attachments", { method: "POST", body });
      if (!r.ok) throw new Error("upload");
    },
    onSuccess: () => void qc.invalidateQueries({ queryKey: ["portal", "attachments"] }),
    onError: () => toast.error(t("error")),
  });

  const fields = Object.entries(rec.data ?? {}).filter(([k]) => k !== "id" && k !== "object");

  return (
    <div className="mx-auto max-w-xl space-y-6 p-8">
      <h1 className="text-xl font-semibold">{t("portal.title")}</h1>
      {rec.isError ? <p className="text-sm text-red-600">{t("portal.invalid")}</p> : null}
      <Card className="space-y-2 p-4">
        {fields.length === 0 && !rec.isLoading ? <p className="text-sm text-zinc-500">{t("empty")}</p> : null}
        {fields.map(([k, v]) => (
          <div key={k} className="flex justify-between gap-4 text-sm">
            <span className="text-zinc-500">{k}</span>
            <span className="font-medium">{v == null ? "—" : String(v)}</span>
          </div>
        ))}
      </Card>
      <section>
        <h2 className="mb-2 text-sm font-semibold">{t("portal.comments")}</h2>
        <ul className="mb-3 space-y-2">
          {(comments.data ?? []).map((c) => (
            <li key={c.id} className="rounded border border-zinc-100 p-2 text-sm">
              <p className="text-xs text-zinc-400">{c.author_name}</p>
              <p>{c.body}</p>
            </li>
          ))}
        </ul>
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (comment.trim()) post.mutate();
          }}
        >
          <Input value={comment} onChange={(e) => setComment(e.target.value)} placeholder={t("portal.commentPh")} />
          <Button type="submit" disabled={!comment.trim()}>
            {t("portal.post")}
          </Button>
        </form>
      </section>
      <section>
        <h2 className="mb-2 text-sm font-semibold">{t("portal.files")}</h2>
        <ul className="mb-3 text-sm">
          {(files.data ?? []).map((f) => (
            <li key={f.id}>
              <a className="underline" href={`/api/v2/portal/attachments/${f.id}/download`}>
                {f.name}
              </a>
            </li>
          ))}
        </ul>
        <Input
          type="file"
          onChange={(e) => {
            const file = e.target.files?.[0];
            if (file) upload.mutate(file);
          }}
        />
      </section>
    </div>
  );
}
