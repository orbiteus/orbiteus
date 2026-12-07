import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";

import { KnowledgePage } from "@/features/knowledge/KnowledgePage";
import i18n from "@/lib/i18n";

void i18n;

vi.mock("@/lib/api", () => ({
  readCookie: () => "csrf",
}));

describe("KnowledgePage", () => {
  it("renders search hits from the mocked API", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({
        json: async () => ({
          mode: "full_text",
          results: [{ document_title: "Returns", content: "photograph pallets" }],
        }),
      })),
    );
    render(<KnowledgePage />);
    await userEvent.type(screen.getByRole("textbox"), "pallets");
    await userEvent.click(screen.getByRole("button"));
    expect(await screen.findByText("Returns")).toBeInTheDocument();
  });
});
