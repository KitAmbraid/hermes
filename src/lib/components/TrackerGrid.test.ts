import { describe, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/svelte";
import TrackerGrid from "./TrackerGrid.svelte";
import type { TrackerView } from "../types";

const view: TrackerView = {
  id: "t1",
  packId: "ffxiv-zodiac",
  variants: [
    { id: "PLD", label: "PLD" },
    { id: "WAR", label: "WAR" },
  ],
  stages: [
    {
      id: "relic",
      label: "Relic",
      locked: false,
      perVariant: [
        { variantId: "PLD", locked: false, progress: { done: 5, total: 12 }, objectives: [] },
        { variantId: "WAR", locked: false, progress: { done: 3, total: 12 }, objectives: [] },
      ],
      materials: [],
    },
    {
      id: "zenith",
      label: "Zenith",
      locked: true,
      perVariant: [
        { variantId: "PLD", locked: true, progress: { done: 0, total: 3 }, objectives: [] },
        { variantId: "WAR", locked: true, progress: { done: 0, total: 3 }, objectives: [] },
      ],
      materials: [],
    },
  ],
};

describe("TrackerGrid", () => {
  test("renders a row per stage and a progress cell per variant", () => {
    render(TrackerGrid, { props: { view, onCellClick: vi.fn() } });

    expect(screen.getByText("PLD")).toBeInTheDocument();
    expect(screen.getByText("WAR")).toBeInTheDocument();
    expect(screen.getByText("Relic")).toBeInTheDocument();
    expect(screen.getByText("5/12")).toBeInTheDocument();
    expect(screen.getByText("3/12")).toBeInTheDocument();
  });

  test("disables cells in a locked stage", () => {
    render(TrackerGrid, { props: { view, onCellClick: vi.fn() } });

    const lockedCells = screen.getAllByText("0/3", { selector: "button" });
    for (const lockedCell of lockedCells) {
      expect(lockedCell).toBeDisabled();
    }
  });

  test("only the locked variant's cell is disabled", () => {
    const mixed: TrackerView = {
      ...view,
      stages: [
        view.stages[0],
        {
          ...view.stages[1],
          locked: false,
          perVariant: [
            { variantId: "PLD", locked: false, progress: { done: 1, total: 3 }, objectives: [] },
            { variantId: "WAR", locked: true, progress: { done: 0, total: 3 }, objectives: [] },
          ],
        },
      ],
    };
    render(TrackerGrid, { props: { view: mixed, onCellClick: vi.fn() } });

    expect(screen.getByText("1/3", { selector: "button" })).not.toBeDisabled();
    expect(screen.getByText("0/3", { selector: "button" })).toBeDisabled();
  });
});
