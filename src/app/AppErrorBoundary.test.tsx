import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { AppErrorBoundary } from "./AppErrorBoundary";

let shouldThrow = true;

function Example() {
  if (shouldThrow) throw new Error("render failed");
  return <p> recovered </p>;
}

describe("AppErrorBoundary", () => {
  it("offers a retry after a render error", async () => {
    shouldThrow = true;
    const user = userEvent.setup();
    render(
      <AppErrorBoundary>
        <Example />
      </AppErrorBoundary>,
    );

    expect(screen.getByRole("alert")).toHaveTextContent("render failed");
    shouldThrow = false;
    await user.click(screen.getByRole("button", { name: "重试" }));
    expect(screen.getByText("recovered")).toBeInTheDocument();
  });
});
