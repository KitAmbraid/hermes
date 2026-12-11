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
        { variantId: "PLD", progress: { done: 5, total: 12 }, objectives: [] },
        { variantId: "WAR", progress: { done: 3, total: 12 }, objectives: [] },
      ],
      materials: [],
    },
    {
      id: "zenith",
      label: "Zenith",
      locked: true,
      perVariant: [
        { variantId: "PLD", progress: { done: 0, total: 3 }, objectives: [] },
        { variantId: "WAR", progress: { done: 0, total: 3 }, objectives: [] },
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
});
