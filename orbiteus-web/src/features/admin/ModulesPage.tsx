import { Card } from "@/components/ui/card";

const CORE = [
  { name: "Base", code: "base", note: "Always on" },
  { name: "Locales", code: "locales", note: "Always on" },
  { name: "Authentication", code: "auth", note: "Always on" },
];

export function ModulesPage() {
  return (
    <div>
      <h1 className="mb-4 text-xl font-semibold">Module catalog</h1>
      <div className="grid gap-4 md:grid-cols-3">
        {CORE.map((c) => (
          <Card key={c.code}>
            <h2 className="font-semibold">{c.name}</h2>
            <p className="text-sm text-zinc-500">{c.note}</p>
          </Card>
        ))}
      </div>
    </div>
  );
}
