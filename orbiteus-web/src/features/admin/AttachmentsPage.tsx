import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { matchesQuery } from "@/lib/filter";
import { formatBytes } from "@/lib/format";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = {
  id: string;
  object: string;
  record_id: string;
  name: string;
  mime_type: string;
  size_bytes: number;
};

export function AttachmentsPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [qtext, setQtext] = useState("");
  const [open, setOpen] = useState(false);
  const [objectPath, setObjectPath] = useState("base/company");
  const [recordId, setRecordId] = useState("");
  const [file, setFile] = useState<File | null>(null);

  const q = useQuery({
    queryKey: ["admin", "attachments"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/attachments")).json()),
  });
  const rows = useMemo(
    () => (q.data ?? []).filter((r) => matchesQuery([r.name, r.object, r.mime_type], qtext)),
    [q.data, qtext],
  );

  const upload = useMutation({
    mutationFn: async () => {
      if (!file || !recordId.trim()) throw new Error("file");
      const fd = new FormData();
      fd.append("file", file);
      const r = await apiFetch(`/api/v2/objects/${objectPath}/${recordId}/attachments`, {
        method: "POST",
        body: fd,
      });
      if (!r.ok) throw new Error("upload failed");
    },
    onSuccess: () => {
      toast.success("Attachment uploaded");
      setOpen(false);
      setFile(null);
      void qc.invalidateQueries({ queryKey: ["admin", "attachments"] });
    },
    onError: () => toast.error("Could not upload attachment"),
  });

  const remove = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/attachments/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => {
      toast.success("Attachment deleted");
      void qc.invalidateQueries({ queryKey: ["admin", "attachments"] });
    },
    onError: () => toast.error("Could not delete attachment"),
  });

  return (
    <div>
      <PageHeader title={t("nav.attachments")} />
      <WorkplaceToolbar
        query={qtext}
        onQuery={setQtext}
        placeholder="Search…"
        count={q.isLoading ? undefined : rows.length}
      >
        <Button type="button" onClick={() => setOpen(true)}>
          <Plus className="h-4 w-4" />
          New
        </Button>
      </WorkplaceToolbar>
      <QueryTable
        query={q}
        rows={rows}
        empty="No attachments."
        rowKey={(r) => r.id}
        columns={[
          { key: "n", header: "Name", cell: (r) => <span className="font-medium">{r.name}</span> },
          { key: "o", header: "Object", cell: (r) => <code className="text-xs">{r.object}</code> },
          { key: "m", header: "MIME", cell: (r) => r.mime_type },
          { key: "s", header: "Size", cell: (r) => formatBytes(r.size_bytes) },
          {
            key: "d",
            header: "",
            cell: (r) => (
              <div className="flex gap-2">
                <a className="text-sm underline" href={`/api/v2/attachments/${r.id}/download`}>
                  Download
                </a>
                <ConfirmDelete onConfirm={() => remove.mutate(r.id)} />
              </div>
            ),
          },
        ]}
      />
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <DialogTitle className="mb-3 text-lg font-semibold">Upload attachment</DialogTitle>
          <form
            className="grid gap-3"
            onSubmit={(e) => {
              e.preventDefault();
              upload.mutate();
            }}
          >
            <div>
              <Label htmlFor="att-obj">Object (module/object)</Label>
              <Input id="att-obj" value={objectPath} onChange={(e) => setObjectPath(e.target.value)} />
            </div>
            <div>
              <Label htmlFor="att-rec">Record id</Label>
              <Input id="att-rec" value={recordId} onChange={(e) => setRecordId(e.target.value)} />
            </div>
            <div>
              <Label htmlFor="att-file">File</Label>
              <Input
                id="att-file"
                type="file"
                onChange={(e) => setFile(e.target.files?.[0] ?? null)}
              />
            </div>
            <Button type="submit" disabled={!file || !recordId.trim() || upload.isPending}>
              Upload
            </Button>
          </form>
        </DialogContent>
      </Dialog>
    </div>
  );
}
