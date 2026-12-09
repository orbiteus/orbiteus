import type { ReactNode } from "react";
import { ArrowLeft } from "lucide-react";
import { Link } from "react-router";

import { Button } from "@/components/ui/button";

export function RecordFormShell({
  title,
  backHref,
  backLabel = "Back",
  children,
  footer,
}: {
  title: string;
  backHref: string;
  backLabel?: string;
  children: ReactNode;
  footer?: ReactNode;
}) {
  return (
    <div className="mx-auto max-w-3xl space-y-4">
      <Button variant="ghost" size="sm" asChild className="-ml-2">
        <Link to={backHref}>
          <ArrowLeft className="h-4 w-4" />
          {backLabel}
        </Link>
      </Button>
      <h1 className="text-xl font-semibold tracking-tight">{title}</h1>
      {children}
      {footer ? <div className="flex flex-wrap gap-2 border-t border-zinc-200 pt-4">{footer}</div> : null}
    </div>
  );
}
