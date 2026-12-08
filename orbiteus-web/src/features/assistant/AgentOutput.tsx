import { Bar, BarChart, CartesianGrid, Line, LineChart, Pie, PieChart, XAxis, YAxis } from "recharts";

import type { AgentBlock, ChartSpec } from "@/features/assistant/agentBlocks";
import { splitAgentBlocks } from "@/features/assistant/agentBlocks";

function ChartBlock({ spec }: { spec: ChartSpec }) {
  const data = spec.categories.map((c, i) => {
    const row: Record<string, string | number> = { name: c };
    for (const s of spec.series) {
      row[s.name] = s.data[i] ?? 0;
    }
    return row;
  });
  const title = spec.title ?? "Chart";
  if (spec.type === "pie") {
    const pie = spec.categories.map((c, i) => ({
      name: c,
      value: spec.series[0]?.data[i] ?? 0,
    }));
    return (
      <div className="mt-2">
        <p className="mb-1 text-sm font-medium">{title}</p>
        <PieChart width={320} height={200}>
          <Pie data={pie} dataKey="value" nameKey="name" cx="50%" cy="50%" outerRadius={70} fill="#18181b" />
        </PieChart>
      </div>
    );
  }
  if (spec.type === "line") {
    return (
      <div className="mt-2">
        <p className="mb-1 text-sm font-medium">{title}</p>
        <LineChart width={360} height={200} data={data}>
          <CartesianGrid strokeDasharray="3 3" />
          <XAxis dataKey="name" />
          <YAxis />
          {spec.series.map((s) => (
            <Line key={s.name} type="monotone" dataKey={s.name} stroke="#18181b" />
          ))}
        </LineChart>
      </div>
    );
  }
  return (
    <div className="mt-2">
      <p className="mb-1 text-sm font-medium">{title}</p>
      <BarChart width={360} height={200} data={data}>
        <CartesianGrid strokeDasharray="3 3" />
        <XAxis dataKey="name" />
        <YAxis />
        {spec.series.map((s) => (
          <Bar key={s.name} dataKey={s.name} fill="#18181b" />
        ))}
      </BarChart>
    </div>
  );
}

function BlockView({ block }: { block: AgentBlock }) {
  switch (block.kind) {
    case "text":
      return <p className="whitespace-pre-wrap text-sm text-zinc-700">{block.text}</p>;
    case "chart":
      return <ChartBlock spec={block.spec} />;
    case "table":
      return (
        <table className="mt-2 w-full text-left text-sm">
          <thead>
            <tr>
              {block.spec.headers.map((h) => (
                <th key={h} className="border-b px-2 py-1">
                  {h}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {block.spec.rows.map((r, i) => (
              <tr key={i}>
                {r.map((c, j) => (
                  <td key={j} className="border-b px-2 py-1">
                    {c}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      );
    default: {
      const _x: never = block;
      return _x;
    }
  }
}

export function AgentOutput({ text }: { text: string }) {
  const blocks = splitAgentBlocks(text);
  return (
    <div className="space-y-2">
      {blocks.map((b, i) => (
        <BlockView key={i} block={b} />
      ))}
    </div>
  );
}
