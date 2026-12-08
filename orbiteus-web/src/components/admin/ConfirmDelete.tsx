import { useState } from "react";

import { Button } from "@/components/ui/button";

export function ConfirmDelete({
  label = "Delete",
  onConfirm,
  disabled,
}: {
  label?: string;
  onConfirm: () => void;
  disabled?: boolean;
}) {
  const [open, setOpen] = useState(false);
  if (!open) {
    return (
      <Button type="button" size="sm" variant="destructive" disabled={disabled} onClick={() => setOpen(true)}>
        {label}
      </Button>
    );
  }
  return (
    <div className="flex gap-1">
      <Button
        type="button"
        size="sm"
        variant="destructive"
        onClick={() => {
          onConfirm();
          setOpen(false);
        }}
      >
        Confirm
      </Button>
      <Button type="button" size="sm" variant="outline" onClick={() => setOpen(false)}>
        Cancel
      </Button>
    </div>
  );
}
