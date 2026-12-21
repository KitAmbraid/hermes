import { afterEach, describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import TrackerGrid from "./TrackerGrid.svelte";
import type { TrackerView } from "../types";

const view: TrackerView = {
  id: "t1",
  packId: "test-variants",
  packType: "variants",
  notes: {},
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
        { variantId: "PLD", locked: false, skipped: false, missing: [], started: false, progress: { done: 5, total: 12 }, objectives: [], openGroups: [] },
        { variantId: "WAR", locked: false, skipped: false, missing: [], started: false, progress: { done: 3, total: 12 }, objectives: [], openGroups: [] },
      ],
      materials: [],
    },
    {
      id: "zenith",
      label: "Zenith",
      locked: true,
      perVariant: [
        { variantId: "PLD", locked: true, skipped: false, missing: [], started: false, progress: { done: 0, total: 3 }, objectives: [], openGroups: [] },
        { variantId: "WAR", locked: true, skipped: false, missing: [], started: false, progress: { done: 0, total: 3 }, objectives: [], openGroups: [] },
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
            { variantId: "PLD", locked: false, skipped: false, missing: [], started: false, progress: { done: 1, total: 3 }, objectives: [], openGroups: [] },
            { variantId: "WAR", locked: true, skipped: false, missing: [], started: false, progress: { done: 0, total: 3 }, objectives: [], openGroups: [] },
          ],
        },
      ],
    };
    render(TrackerGrid, { props: { view: mixed, onCellClick: vi.fn() } });

    expect(screen.getByText("1/3", { selector: "button" })).not.toBeDisabled();
    expect(screen.getByText("0/3", { selector: "button" })).toBeDisabled();
  });

  test("a skipped cell is empty and not clickable", () => {
    const skipping: TrackerView = {
      ...view,
      stages: [
        {
          id: "arr-1-30",
          label: "1–30",
          locked: false,
          perVariant: [
            { variantId: "PLD", locked: false, skipped: false, missing: [], started: false, progress: { done: 2, total: 5 }, objectives: [], openGroups: [] },
            { variantId: "WAR", locked: false, skipped: true, missing: [], started: false, progress: { done: 0, total: 0 }, objectives: [], openGroups: [] },
          ],
          materials: [],
        },
      ],
    };
    const { container } = render(TrackerGrid, { props: { view: skipping, onCellClick: vi.fn() } });

    expect(screen.getAllByRole("button", { name: /\d+\/\d+/ })).toHaveLength(1);
    expect(screen.queryByText("0/0")).toBeNull();
    const warCell = container.querySelectorAll("tbody td")[1];
    expect(warCell).toHaveClass("skipped");
    expect(warCell.querySelector("button")).toBeNull();
  });
});

// jsdom has no PointerEvent, so pointer events would lose clientX and pointerId.
class TestPointerEvent extends MouseEvent {
  pointerId: number;
  constructor(type: string, init: PointerEventInit = {}) {
    super(type, init);
    this.pointerId = init.pointerId ?? 0;
  }
}
globalThis.PointerEvent ??= TestPointerEvent as unknown as typeof PointerEvent;

describe("TrackerGrid variant reordering", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  const three: TrackerView = {
    ...view,
    variants: [...view.variants, { id: "MNK", label: "MNK" }],
    stages: view.stages.map((s) => ({
      ...s,
      perVariant: [
        ...s.perVariant,
        { variantId: "MNK", locked: s.locked, skipped: false, missing: [], started: false, progress: { done: 1, total: 12 }, objectives: [], openGroups: [] },
      ],
    })),
  };

  function handle(label: string) {
    return screen.getByRole("button", { name: new RegExp(`^${label}, column`) });
  }

  test("column headers are plain text when the grid can't reorder", () => {
    render(TrackerGrid, { props: { view, onCellClick: vi.fn() } });
    expect(screen.queryByRole("button", { name: /column/ })).toBeNull();
  });

  test("arrow keys move a column and report the full new order", async () => {
    const onReorder = vi.fn();
    render(TrackerGrid, { props: { view: three, onCellClick: vi.fn(), onReorder } });

    await fireEvent.keyDown(handle("PLD"), { key: "ArrowRight" });
    expect(onReorder).toHaveBeenLastCalledWith(["WAR", "PLD", "MNK"]);

    await fireEvent.keyDown(handle("MNK"), { key: "Home" });
    expect(onReorder).toHaveBeenLastCalledWith(["MNK", "PLD", "WAR"]);
  });

  test("moving past either edge does nothing", async () => {
    const onReorder = vi.fn();
    render(TrackerGrid, { props: { view: three, onCellClick: vi.fn(), onReorder } });

    await fireEvent.keyDown(handle("PLD"), { key: "ArrowLeft" });
    await fireEvent.keyDown(handle("MNK"), { key: "ArrowRight" });
    expect(onReorder).not.toHaveBeenCalled();
  });

  test("dragging a header across columns reorders them on release", async () => {
    // Three 100px-wide columns starting at x=100.
    const order = ["PLD", "WAR", "MNK"];
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const i = order.indexOf(this.dataset.variant ?? "");
      const left = 100 + i * 100;
      return { left, right: left + 100, top: 0, bottom: 40, width: 100, height: 40, x: left, y: 0 } as DOMRect;
    });
    const onReorder = vi.fn();
    render(TrackerGrid, { props: { view: three, onCellClick: vi.fn(), onReorder } });

    const pld = handle("PLD");
    await fireEvent.pointerDown(pld, { pointerId: 1, button: 0, clientX: 150 });
    await fireEvent.pointerMove(pld, { pointerId: 1, clientX: 280 });
    // While dragging, the columns already show the new order.
    const headers = screen.getAllByRole("columnheader").map((th) => th.textContent?.trim());
    expect(headers.slice(1)).toEqual(["WAR", "PLD", "MNK"]);
    expect(onReorder).not.toHaveBeenCalled();

    await fireEvent.pointerMove(pld, { pointerId: 1, clientX: 350 });
    await fireEvent.pointerUp(pld, { pointerId: 1, clientX: 350 });
    expect(onReorder).toHaveBeenCalledWith(["WAR", "MNK", "PLD"]);
  });

  test("a press without movement does not reorder", async () => {
    const onReorder = vi.fn();
    render(TrackerGrid, { props: { view: three, onCellClick: vi.fn(), onReorder } });

    const pld = handle("PLD");
    await fireEvent.pointerDown(pld, { pointerId: 1, button: 0, clientX: 150 });
    await fireEvent.pointerUp(pld, { pointerId: 1, clientX: 151 });
    expect(onReorder).not.toHaveBeenCalled();
  });
});
