import { expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/svelte";
import AddReviewDialog from "./AddReviewDialog.svelte";
import type { AddPreview } from "../types";

function preview(variantIds: string[]): Extract<AddPreview, { status: "new" }> {
  return {
    status: "new",
    token: "tok",
    file: { fileName: "p.yaml", sizeBytes: 2048, folder: "~/Downloads" },
    pack: { id: "p", name: "Research", game: "Coral Island", version: 1, stageNames: ["A", "B"], variantIds },
    trackersWaiting: 0,
    lookalike: null,
  };
}

function setup(variantIds: string[]) {
  render(AddReviewDialog, {
    props: {
      preview: preview(variantIds),
      busy: false,
      staleNote: false,
      onConfirm: vi.fn(),
      onCancel: vi.fn(),
      onChangeFile: vi.fn(),
    },
  });
}

test("lists the pack's variants", () => {
  setup(["PLD", "WAR"]);
  expect(screen.getByText("Variants")).toBeInTheDocument();
  expect(screen.getByText("WAR")).toBeInTheDocument();
});

test("a pack without variants has no Variants row", () => {
  setup([]);
  expect(screen.queryByText("Variants")).not.toBeInTheDocument();
});
