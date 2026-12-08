import { useState } from "react";

import { cn } from "@/lib/utils";

const STATIC_FALLBACK = "/branding/logo.svg";
const MARK_FALLBACK = "/branding/mark.svg";

export function BrandLogo({
  src,
  alt,
  className,
  mark = false,
}: {
  src?: string;
  alt: string;
  className?: string;
  mark?: boolean;
}) {
  const [failed, setFailed] = useState(false);
  const primary = src && src.length > 0 ? src : mark ? MARK_FALLBACK : STATIC_FALLBACK;
  const shown = failed ? (mark ? MARK_FALLBACK : STATIC_FALLBACK) : primary;
  return (
    <img
      src={shown}
      alt={alt}
      className={cn("object-contain", className)}
      onError={() => setFailed(true)}
    />
  );
}
