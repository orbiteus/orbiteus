import type { ReactNode } from "react";

import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";

export function RecordDialog({
  open,
  onOpenChange,
  title,
  description,
  children,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  children: ReactNode;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogTitle className="text-base font-semibold tracking-tight">{title}</DialogTitle>
        {description ? (
          <DialogDescription className="mt-1 mb-4 text-sm text-zinc-500">{description}</DialogDescription>
        ) : (
          <div className="mb-4" />
        )}
        {children}
      </DialogContent>
    </Dialog>
  );
}
