/** Case-insensitive substring match across display fields (list search). */
export function matchesQuery(hay: unknown[], q: string): boolean {
  const n = q.trim().toLowerCase();
  if (!n) return true;
  return hay.some((h) => String(h ?? "").toLowerCase().includes(n));
}
