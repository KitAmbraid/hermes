import { describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import FailedPackCard from "./FailedPackCard.svelte";
import type { Problem } from "../types";

const first: Problem = { message: "a list was opened but never closed", hint: null, line: 1, column: 7, path: "" };
const second: Problem = { message: "unknown field", hint: "Check the spelling", line: 4, column: 3, path: "stages[0]" };

function setup(problems: Problem[]) {
  const handlers = { onReload: vi.fn(), onReveal: vi.fn(), onRemove: vi.fn() };
  render(FailedPackCard, {
    props: { entry: { status: "failed", fileName: "broken.yaml", problems, declaredId: null }, ...handlers },
  });
  return handlers;
}

describe("FailedPackCard", () => {
  test("shows the first problem with line and column", () => {
    setup([first]);
    expect(screen.getByText("broken.yaml")).toBeInTheDocument();
    expect(screen.getByText("Couldn't load")).toBeInTheDocument();
    expect(
      screen.getByText(
        "Line 1, column 7: a list was opened but never closed. Fix the file and press Reload, or remove it.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByText(/Show all/)).not.toBeInTheDocument();
  });

  test("Show all 2 problems reveals both", async () => {
    setup([first, second]);
    await fireEvent.click(screen.getByRole("button", { name: "Show all 2 problems" }));
    expect(screen.getByRole("list")).toHaveTextContent("a list was opened but never closed");
    expect(screen.getByRole("list")).toHaveTextContent("unknown field");
    expect(screen.getByRole("list")).toHaveTextContent("line 4 · stages[0]");
  });

  test("buttons call their handlers", async () => {
    const h = setup([first]);
    await fireEvent.click(screen.getByRole("button", { name: "Reload" }));
    await fireEvent.click(screen.getByRole("button", { name: "Show in folder" }));
    await fireEvent.click(screen.getByRole("button", { name: "Remove file" }));
    expect(h.onReload).toHaveBeenCalled();
    expect(h.onReveal).toHaveBeenCalled();
    expect(h.onRemove).toHaveBeenCalled();
  });
});
