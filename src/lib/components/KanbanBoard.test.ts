import { describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import KanbanBoard from "./KanbanBoard.svelte";
import type { StageView, TrackerView, VariantStageProgress } from "../types";

function stage(id: string, label: string, over: Partial<VariantStageProgress> = {}): StageView {
  const cell: VariantStageProgress = {
    variantId: "_",
    locked: false,
    missing: [],
    started: false,
    skipped: false,
    progress: { done: 0, total: 3 },
    objectives: [],
    openGroups: [],
    ...over,
  };
  return { id, label, locked: cell.locked, perVariant: [cell], materials: [] };
}

const view: TrackerView = {
  id: "t",
  packId: "coral",
  packType: "kanban",
  variants: [{ id: "_", label: "_" }],
  stages: [
    stage("pick1", "Bronze Pickaxe", { started: true, progress: { done: 1, total: 3 } }),
    stage("pick2", "Silver Pickaxe", { locked: true, missing: ["Bronze Pickaxe"] }),
    stage("axe1", "Copper Axe"),
    stage("hoe1", "Bronze Hoe", { started: true, progress: { done: 3, total: 3 } }),
    stage("gold", "Gold Pickaxe", { locked: true, missing: ["Silver Pickaxe", "Copper Axe"] }),
  ],
  notes: { pick1: "chest 2\nnext to the barn", pick2: "save bars" },
};

function setup(selectedStageId: string | null = null) {
  const onCardClick = vi.fn();
  render(KanbanBoard, { props: { view, selectedStageId, onCardClick } });
  return onCardClick;
}

function column(label: RegExp) {
  return screen.getByRole("region", { name: label });
}

describe("KanbanBoard", () => {
  test("renders four columns with counts", () => {
    setup();
    const headings = screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent?.trim());
    expect(headings).toEqual(["Locked (2)", "Not started (1)", "In progress (1)", "Done (1)"]);
    expect(within(column(/^Locked/)).getAllByRole("button").map((b) => b.dataset.stage)).toEqual([
      "pick2",
      "gold",
    ]);
  });

  test("card shows name, done/total and first line of the note", () => {
    setup();
    const card = within(column(/^In progress/)).getByRole("button");
    expect(card).toHaveTextContent("Bronze Pickaxe");
    expect(card).toHaveTextContent("1/3");
    expect(card).toHaveTextContent("chest 2");
    expect(card).not.toHaveTextContent("next to the barn");
  });

  test("locked card lists what it still needs", () => {
    setup();
    const cards = within(column(/^Locked/)).getAllByRole("button");
    expect(cards[0]).toHaveTextContent("Needs: Bronze Pickaxe");
    expect(cards[1]).toHaveTextContent("Needs: Silver Pickaxe, Copper Axe");
  });

  test("clicking any card, locked included, calls onCardClick", async () => {
    const onCardClick = setup();
    await fireEvent.click(within(column(/^Locked/)).getAllByRole("button")[0]);
    await fireEvent.click(within(column(/^Not started/)).getByRole("button"));
    expect(onCardClick.mock.calls).toEqual([["pick2"], ["axe1"]]);
  });

  test("selected card is pressed", () => {
    setup("axe1");
    expect(within(column(/^Not started/)).getByRole("button")).toHaveAttribute("aria-pressed", "true");
    expect(within(column(/^Done/)).getByRole("button")).toHaveAttribute("aria-pressed", "false");
  });
});
