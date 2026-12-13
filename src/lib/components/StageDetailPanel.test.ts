import { describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import StageDetailPanel from "./StageDetailPanel.svelte";
import type { ObjectiveView } from "../types";

const counter = (value: number): ObjectiveView => ({
  id: "priest",
  label: "Priest",
  kind: "counter",
  value,
  target: 8,
  source: null,
  note: null,
  costs: [],
  groupId: null,
  groupLabel: null,
});

function setup(objective: ObjectiveView) {
  const onChange = vi.fn();
  render(StageDetailPanel, {
    props: { stageLabel: "Relic", variantLabel: "BLM", objectives: [objective], onChange, onClose: vi.fn() },
  });
  return onChange;
}

describe("StageDetailPanel materials", () => {
  test("shows each material's label and qty", () => {
    render(StageDetailPanel, {
      props: {
        stageLabel: "Atma",
        variantLabel: "BLM",
        objectives: [],
        materials: [
          {
            groupId: null,
            groupLabel: null,
            costs: [{ label: "poetics", qty: 100 }],
          },
        ],
        onChange: vi.fn(),
        onClose: vi.fn(),
      },
    });

    expect(screen.getByText("Materials")).toBeInTheDocument();
    expect(screen.getByText("poetics")).toBeInTheDocument();
    expect(screen.getByText("×100")).toBeInTheDocument();
  });

  test("hides the materials section when there are none", () => {
    setup(counter(0));
    expect(screen.queryByText("Materials")).not.toBeInTheDocument();
  });
});

describe("StageDetailPanel step source", () => {
  test("shows a step's source and note under its label", () => {
    render(StageDetailPanel, {
      props: {
        stageLabel: "Animus",
        variantLabel: "BLM",
        objectives: [
          {
            ...counter(0),
            id: "fate_bellyful",
            label: "Bellyful",
            kind: "check",
            target: null,
            source: "Coerthas - Coerthas Central Highlands - Camp Dragonhead",
            note: "FATE at (34, 14)",
          },
        ],
        onChange: vi.fn(),
        onClose: vi.fn(),
      },
    });

    expect(screen.getByText("Coerthas - Coerthas Central Highlands - Camp Dragonhead")).toBeInTheDocument();
    expect(screen.getByText("FATE at (34, 14)")).toBeInTheDocument();
  });
});

describe("StageDetailPanel groups", () => {
  const check = (id: string, groupId: string | null, groupLabel: string | null, value = 0): ObjectiveView => ({
    id,
    label: id,
    kind: "check",
    value,
    target: null,
    source: null,
    note: null,
    costs: [],
    groupId,
    groupLabel,
  });

  test("renders each group's objectives together under its heading", () => {
    render(StageDetailPanel, {
      props: {
        stageLabel: "Animus",
        variantLabel: "BLM",
        objectives: [
          check("loose", null, null),
          check("a1", "skyfire_i", "Skyfire I", 1),
          check("a2", "skyfire_i", "Skyfire I"),
          check("b1", "skyfire_ii", "Skyfire II"),
        ],
        materials: [
          {
            groupId: "skyfire_i",
            groupLabel: "Skyfire I",
            costs: [{ label: "poetics", qty: 100 }],
          },
        ],
        onChange: vi.fn(),
        onClose: vi.fn(),
      },
    });

    const first = within(screen.getByRole("region", { name: "Skyfire I" }));
    expect(first.getByRole("heading", { name: "Skyfire I" })).toBeInTheDocument();
    expect(first.getByLabelText("a1")).toBeInTheDocument();
    expect(first.getByLabelText("a2")).toBeInTheDocument();
    expect(first.queryByLabelText("b1")).not.toBeInTheDocument();
    expect(first.getByText("poetics")).toBeInTheDocument();
    expect(first.getByText("1")).toBeInTheDocument();

    const second = within(screen.getByRole("region", { name: "Skyfire II" }));
    expect(second.getByLabelText("b1")).toBeInTheDocument();

    // A group's materials live inside its section, not in the stage-wide list.
    expect(screen.queryByRole("heading", { name: "Materials" })).not.toBeInTheDocument();
  });
});

describe("StageDetailPanel counter stepper", () => {
  test("increase and decrease change the value by one", async () => {
    const onChange = setup(counter(3));
    await fireEvent.click(screen.getByRole("button", { name: "Increase Priest" }));
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ id: "priest" }), 4);
    await fireEvent.click(screen.getByRole("button", { name: "Decrease Priest" }));
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ id: "priest" }), 2);
  });

  test("buttons are disabled at the bounds", () => {
    setup(counter(8));
    expect(screen.getByRole("button", { name: "Increase Priest" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Decrease Priest" })).not.toBeDisabled();
  });
});

describe("StageDetailPanel mark all done", () => {
  function renderPanel(progress: { done: number; total: number } | null, onCompleteAll?: () => void) {
    render(StageDetailPanel, {
      props: {
        stageLabel: "Relic",
        variantLabel: "BLM",
        objectives: [counter(0)],
        progress,
        onChange: vi.fn(),
        onClose: vi.fn(),
        onCompleteAll,
      },
    });
  }

  test("calls onCompleteAll when clicked", async () => {
    const onCompleteAll = vi.fn();
    renderPanel({ done: 0, total: 1 }, onCompleteAll);
    await fireEvent.click(screen.getByRole("button", { name: "Mark all done" }));
    expect(onCompleteAll).toHaveBeenCalledTimes(1);
  });

  test("is disabled when the cell is complete", () => {
    renderPanel({ done: 1, total: 1 }, vi.fn());
    expect(screen.getByRole("button", { name: "Mark all done" })).toBeDisabled();
  });

  test("is disabled without progress", () => {
    renderPanel(null, vi.fn());
    expect(screen.getByRole("button", { name: "Mark all done" })).toBeDisabled();
  });

  test("is not shown without the callback", () => {
    renderPanel({ done: 0, total: 1 });
    expect(screen.queryByRole("button", { name: "Mark all done" })).toBeNull();
  });
});

describe("StageDetailPanel counter checkbox", () => {
  test("ticking sets the counter to its target", async () => {
    const onChange = setup(counter(3));
    const box = screen.getByRole("checkbox", { name: "Complete Priest" });
    expect(box).not.toBeChecked();
    await fireEvent.click(box);
    expect(onChange).toHaveBeenCalledWith(expect.objectContaining({ id: "priest" }), 8);
  });

  test("unticking resets the counter to 0", async () => {
    const onChange = setup(counter(8));
    const box = screen.getByRole("checkbox", { name: "Complete Priest" });
    expect(box).toBeChecked();
    await fireEvent.click(box);
    expect(onChange).toHaveBeenCalledWith(expect.objectContaining({ id: "priest" }), 0);
  });

  test("a counter past its target shows ticked", () => {
    setup(counter(9));
    expect(screen.getByRole("checkbox", { name: "Complete Priest" })).toBeChecked();
  });

  test("the checkbox and the number field are separate controls", () => {
    setup(counter(3));
    expect(screen.getByRole("spinbutton", { name: "Priest" })).toHaveValue(3);
  });
});
