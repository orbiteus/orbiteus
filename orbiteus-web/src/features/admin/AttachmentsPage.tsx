import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { apiFetch } from "@/lib/http";
import { formatBytes } from "@/lib/format";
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
  const qc = useQueryClient();
  const q = useQuery({
    queryKey: ["admin", "attachments"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/attachments")).json()),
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
      <PageHeader
        title="Attachments"
        description="Files linked to canonical records. Download uses the original filename."
      />
      <QueryTable
        query={q}
        empty="No attachments."
        rowKey={(r) => r.id}
        columns={[
          { key: "n", header: "Name", cell: (r) => r.name },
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
    </div>
  );
}
