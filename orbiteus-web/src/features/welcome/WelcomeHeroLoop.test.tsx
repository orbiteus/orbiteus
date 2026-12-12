import { render, screen } from "@testing-library/react";

import { WelcomeHeroLoop } from "@/features/welcome/WelcomeHeroLoop";

it("cycles three diagram scenes", () => {
  render(<WelcomeHeroLoop />);
  expect(screen.getByText(/01/)).toBeInTheDocument();
  expect(screen.getByText(/02/)).toBeInTheDocument();
  expect(screen.getByText(/03/)).toBeInTheDocument();
  expect(screen.getByText(/Single source of truth/i)).toBeInTheDocument();
  expect(screen.getByText(/Machine attention/i)).toBeInTheDocument();
});
