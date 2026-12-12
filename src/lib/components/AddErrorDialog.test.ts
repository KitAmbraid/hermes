import { afterEach, describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import AddErrorDialog from "./AddErrorDialog.svelte";
import { problemsAsText } from "../problemsText";
import type { Problem } from "../types";

const problems: Problem[] = [
  { message: "unknown slot rule", hint: "Check the spelling", line: 4, column: 3, path: "slot_rule" },
  { message: "a list was opened but never closed", hint: null, line: 9, column: 1, path: "stages[1]" },
];

function setup() {
  const handlers = { onClose: vi.fn(), onChooseAnother: vi.fn() };
  render(AddErrorDialog, { props: { fileName: "bad.yaml", problems, ...handlers } });
  return handlers;
}

afterEach(() => vi.restoreAllMocks());

describe("AddErrorDialog", () => {
  test("is a labelled alert dialog listing every problem", () => {
    setup();
    const dialog = screen.getByRole("alertdialog", { name: "This file isn't a pack Hermes can read" });
    expect(dialog).toHaveAttribute("aria-modal", "true");
    expect(screen.getByText("Nothing was installed. Fix the file and try again.")).toBeInTheDocument();
    expect(screen.getByText("bad.yaml")).toBeInTheDocument();
    expect(screen.getByText("line 4 · slot_rule")).toBeInTheDocument();
    expect(screen.getByText("line 9 · stages[1]")).toBeInTheDocument();
  });

  test("Copy details writes the problem text and then reads Copied", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    setup();
    await fireEvent.click(screen.getByRole("button", { name: "Copy details" }));
    expect(writeText).toHaveBeenCalledWith(problemsAsText("bad.yaml", problems));
    expect(await screen.findByRole("button", { name: "Copied" })).toBeInTheDocument();
  });

  test("Close, Escape and Choose another file call their handlers", async () => {
    const h = setup();
    await fireEvent.click(screen.getByRole("button", { name: "Close" }));
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(h.onClose).toHaveBeenCalledTimes(2);
    await fireEvent.click(screen.getByRole("button", { name: "Choose another file" }));
    expect(h.onChooseAnother).toHaveBeenCalledTimes(1);
  });
});
