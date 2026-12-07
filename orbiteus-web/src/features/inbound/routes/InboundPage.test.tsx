import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";

import { InboundPage } from "@/features/inbound/routes/InboundPage";
import { createQueryClient } from "@/lib/query";
import i18n from "@/lib/i18n";

void i18n;

vi.mock("@/lib/api", () => ({
  api: {
    POST: vi.fn(async () => ({
      data: {
        output: {
          items: [{ id: "1", sku: "SKU-1", missing_qty: "2", supplier_id: "s" }],
        },
      },
      error: undefined,
    })),
  },
}));

describe("InboundPage", () => {
  it("renders rows from the mocked action", async () => {
    render(
      <QueryClientProvider client={createQueryClient()}>
        <InboundPage />
      </QueryClientProvider>,
    );
    await userEvent.click(screen.getByRole("button"));
    expect(await screen.findByText("SKU-1")).toBeInTheDocument();
    expect(screen.getByText("2")).toBeInTheDocument();
  });
});
