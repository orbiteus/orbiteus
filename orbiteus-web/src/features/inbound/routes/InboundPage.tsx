import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { useInvokeAction } from "@/features/inbound/api";

type ShortageRow = { id: string; sku: string; missing_qty: string; supplier_id: string };

export function InboundPage() {
  const { t } = useTranslation("inbound");
  const [date, setDate] = useState(() => new Date().toISOString().slice(0, 10));
  const query = useInvokeAction("inbound.query_shortages");
  const rows = (query.data?.output?.items ?? []) as ShortageRow[];

  return (
    <div className="space-y-4">
      <h1 className="text-xl font-semibold">{t("title")}</h1>
      <div className="flex gap-2">
        <Input
          type="date"
          value={date}
          onChange={(e) => setDate(e.target.value)}
          className="w-48"
        />
        <Button onClick={() => query.mutate({ date })} disabled={query.isPending}>
          {t("load")}
        </Button>
      </div>
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>{t("sku")}</TableHead>
            <TableHead>{t("missing")}</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {rows.map((r) => (
            <TableRow key={r.id}>
              <TableCell>{r.sku}</TableCell>
              <TableCell>{r.missing_qty}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  );
}
