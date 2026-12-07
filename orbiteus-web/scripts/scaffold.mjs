#!/usr/bin/env node
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const kind = process.argv[2];
const name = process.argv[3];
if (!kind || !name || !["list", "form", "kanban"].includes(kind)) {
  console.error("usage: pnpm scaffold list|form|kanban <Name>");
  process.exit(1);
}
const dir = join("src/features/generated", name);
mkdirSync(dir, { recursive: true });
const file = join(dir, `${name}${kind[0].toUpperCase()}${kind.slice(1)}Page.tsx`);
const src = `export function ${name}${kind[0].toUpperCase()}${kind.slice(1)}Page() {
  return (
    <div>
      <h1 className="text-xl font-semibold">${name} ${kind}</h1>
      <p className="text-sm text-zinc-500">Scaffolded screen.</p>
    </div>
  );
}
`;
writeFileSync(file, src);
console.log(file);
