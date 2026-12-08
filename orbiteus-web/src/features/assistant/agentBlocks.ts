export type ChartSpec = {
  type: "bar" | "line" | "pie";
  title?: string;
  x_label?: string;
  y_label?: string;
  categories: string[];
  series: { name: string; data: number[] }[];
};

export type TableSpec = {
  headers: string[];
  rows: string[][];
};

export type AgentBlock =
  | { kind: "text"; text: string }
  | { kind: "chart"; spec: ChartSpec }
  | { kind: "table"; spec: TableSpec };

function parseChart(raw: string): ChartSpec | null {
  try {
    const v = JSON.parse(raw) as ChartSpec;
    if (!v || !Array.isArray(v.categories) || !Array.isArray(v.series)) return null;
    if (v.type !== "bar" && v.type !== "line" && v.type !== "pie") return null;
    return v;
  } catch {
    return null;
  }
}

function parseTable(raw: string): TableSpec | null {
  try {
    const v = JSON.parse(raw) as TableSpec;
    if (!v || !Array.isArray(v.headers) || !Array.isArray(v.rows)) return null;
    return v;
  } catch {
    return null;
  }
}

/** Split assistant markdown into text / chart / table fences (F10). */
export function splitAgentBlocks(src: string): AgentBlock[] {
  const re = /```(orbiteus-chart|orbiteus-table)\n([\s\S]*?)```/g;
  const out: AgentBlock[] = [];
  let last = 0;
  let m: RegExpExecArray | null;
  while ((m = re.exec(src)) !== null) {
    const before = src.slice(last, m.index).trim();
    if (before) out.push({ kind: "text", text: before });
    const body = m[2].trim();
    if (m[1] === "orbiteus-chart") {
      const spec = parseChart(body);
      if (spec) out.push({ kind: "chart", spec });
      else out.push({ kind: "text", text: m[0] });
    } else {
      const spec = parseTable(body);
      if (spec) out.push({ kind: "table", spec });
      else out.push({ kind: "text", text: m[0] });
    }
    last = m.index + m[0].length;
  }
  const tail = src.slice(last).trim();
  if (tail) out.push({ kind: "text", text: tail });
  if (out.length === 0 && src) out.push({ kind: "text", text: src });
  return out;
}
