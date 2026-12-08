import { splitAgentBlocks } from "./agentBlocks";

describe("splitAgentBlocks", () => {
  it("parses chart and table fences", () => {
    const src = `Hello
\`\`\`orbiteus-chart
{"type":"bar","title":"Pipeline","categories":["A","B"],"series":[{"name":"V","data":[1,2]}]}
\`\`\`
\`\`\`orbiteus-table
{"headers":["sku","qty"],"rows":[["x","1"]]}
\`\`\`
`;
    const blocks = splitAgentBlocks(src);
    expect(blocks[0]).toEqual({ kind: "text", text: "Hello" });
    expect(blocks[1].kind).toBe("chart");
    if (blocks[1].kind === "chart") expect(blocks[1].spec.title).toBe("Pipeline");
    expect(blocks[2].kind).toBe("table");
  });
});
