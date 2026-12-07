import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";

import { UserEditForm } from "@/features/admin/UserEditForm";
import { CONFLICT_MESSAGE } from "@/lib/problem";
import "@/lib/i18n";

vi.mock("@/lib/api", () => ({
  api: {
    PATCH: vi.fn(async () => ({
      error: {
        status: 412,
        code: "precondition.failed",
        title: "Precondition failed",
      },
      response: { status: 412 },
    })),
  },
}));

describe("UserEditForm", () => {
  it("shows the 412 conflict message", async () => {
    render(
      <UserEditForm user={{ id: "u1", email: "ada@acme.test", name: "Ada", etag: '"1"' }} />,
    );
    await userEvent.click(screen.getByRole("button", { name: /save/i }));
    expect(await screen.findByRole("alert")).toHaveTextContent(CONFLICT_MESSAGE);
  });
});
