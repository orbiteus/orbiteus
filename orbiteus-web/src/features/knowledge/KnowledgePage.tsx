import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { EmptyState, ErrorState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Hit = { document_title?: string; content?: string; score?: number };
type Collection = { id: string; name?: string };
type Document = { id: string; title?: string; status?: string; collection_id?: string };

export function KnowledgePage() {
  const { t } = useTranslation("knowledge");
  const qc = useQueryClient();
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<Hit[] | null>(null);
  const [mode, setMode] = useState("");
  const [searchErr, setSearchErr] = useState<string | null>(null);
  const [colName, setColName] = useState("");
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [collectionId, setCollectionId] = useState("");

  const collections = useQuery({
    queryKey: ["knowledge", "collections"],
    queryFn: async () => {
      const r = await apiFetch("/api/v2/objects/knowledge/collection");
      if (!r.ok) throw new Error("Could not load collections");
      return asItems<Collection>(await r.json());
    },
  });

  const documents = useQuery({
    queryKey: ["knowledge", "documents"],
    queryFn: async () => {
      const r = await apiFetch("/api/v2/objects/knowledge/document");
      if (!r.ok) throw new Error("Could not load documents");
      return asItems<Document>(await r.json());
    },
  });

  const activeCollection = collectionId || collections.data?.[0]?.id || "";

  const createCollection = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/objects/knowledge/collection", {
        method: "POST",
        body: JSON.stringify({ name: colName, visibility: "all" }),
      });
      if (!r.ok) throw new Error("create failed");
      return r.json() as Promise<Collection>;
    },
    onSuccess: (row) => {
      setColName("");
      setCollectionId(row.id);
      toast.success("Collection created");
      void qc.invalidateQueries({ queryKey: ["knowledge", "collections"] });
    },
    onError: () => toast.error("Could not create collection"),
  });

  const createDoc = useMutation({
    mutationFn: async () => {
      const cid = activeCollection;
      if (!cid) throw new Error("Create a collection first");
      const r = await apiFetch("/api/v2/objects/knowledge/document", {
        method: "POST",
        body: JSON.stringify({
          collection_id: cid,
          title,
          source_type: "inline",
          content_text: body,
        }),
      });
      if (!r.ok) throw new Error("create failed");
    },
    onSuccess: () => {
      setTitle("");
      setBody("");
      toast.success("Document created");
      void qc.invalidateQueries({ queryKey: ["knowledge", "documents"] });
    },
    onError: () => toast.error("Could not create document"),
  });

  const removeDoc = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/objects/knowledge/document/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => {
      toast.success("Document deleted");
      void qc.invalidateQueries({ queryKey: ["knowledge", "documents"] });
    },
    onError: () => toast.error("Could not delete document"),
  });

  const removeCol = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/objects/knowledge/collection/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => {
      toast.success("Collection deleted");
      void qc.invalidateQueries({ queryKey: ["knowledge"] });
    },
    onError: () => toast.error("Could not delete collection"),
  });

  async function runSearch() {
    setSearchErr(null);
    const res = await apiFetch("/api/v2/knowledge/search", {
      method: "POST",
      body: JSON.stringify({ query: q, limit: 8 }),
    });
    if (!res.ok) {
      setSearchErr("Search failed");
      return;
    }
    const j = (await res.json()) as { mode?: string; results?: Hit[] };
    setMode(j.mode ?? "");
    setHits(j.results ?? []);
  }

  return (
    <div className="space-y-6">
      <PageHeader title={t("title")} description="Collections and documents indexed for the assistant." />
      <Card className="max-w-xl space-y-3">
        <p className="text-sm font-medium">Search</p>
        <div className="flex gap-2">
          <Input value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("query")} />
          <Button onClick={() => void runSearch()}>{t("search")}</Button>
        </div>
        {mode ? <p className="text-xs text-zinc-500">{mode}</p> : null}
        {searchErr ? <ErrorState message={searchErr} /> : null}
        {hits && hits.length === 0 ? <EmptyState message="No matching passages." /> : null}
        {hits && hits.length > 0 ? (
          <ul className="space-y-2 text-sm">
            {hits.map((h, i) => (
              <li key={i} className="rounded border p-2">
                <p className="font-medium">{h.document_title}</p>
                <p className="text-zinc-600">{h.content}</p>
              </li>
            ))}
          </ul>
        ) : null}
      </Card>
      <Card className="max-w-xl space-y-3">
        <p className="text-sm font-medium">Collection</p>
        <div>
          <Label htmlFor="kn-col">New collection</Label>
          <Input id="kn-col" value={colName} onChange={(e) => setColName(e.target.value)} />
        </div>
        <Button
          type="button"
          disabled={!colName.trim() || createCollection.isPending}
          onClick={() => createCollection.mutate()}
        >
          Create collection
        </Button>
      </Card>
      <QueryTable
        query={collections}
        empty="No collections. Create one to store documents."
        rowKey={(r) => r.id}
        columns={[
          { key: "n", header: "Name", cell: (r) => r.name ?? "—" },
          {
            key: "d",
            header: "",
            cell: (r) => (
              <div className="flex gap-1">
                <Button size="sm" variant="outline" onClick={() => setCollectionId(r.id)}>
                  Use
                </Button>
                <ConfirmDelete onConfirm={() => removeCol.mutate(r.id)} />
              </div>
            ),
          },
        ]}
      />
      <Card className="max-w-xl space-y-3">
        <p className="text-sm font-medium">Create document</p>
        <div>
          <Label htmlFor="kn-title">Title</Label>
          <Input id="kn-title" value={title} onChange={(e) => setTitle(e.target.value)} />
        </div>
        <div>
          <Label htmlFor="kn-body">Text</Label>
          <textarea
            id="kn-body"
            className="mt-1 min-h-24 w-full rounded-md border border-zinc-200 px-2 py-1 text-sm"
            value={body}
            onChange={(e) => setBody(e.target.value)}
          />
        </div>
        <Button
          type="button"
          disabled={!title.trim() || !activeCollection || createDoc.isPending}
          onClick={() => createDoc.mutate()}
        >
          Create document
        </Button>
      </Card>
      <QueryTable
        query={documents}
        empty="No documents."
        rowKey={(r) => r.id}
        columns={[
          { key: "t", header: "Title", cell: (r) => r.title ?? "—" },
          { key: "s", header: "Status", cell: (r) => r.status ?? "—" },
          {
            key: "d",
            header: "",
            cell: (r) => <ConfirmDelete onConfirm={() => removeDoc.mutate(r.id)} />,
          },
        ]}
      />
    </div>
  );
}
