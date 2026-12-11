import { describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import StageDetailPanel from "./StageDetailPanel.svelte";
import type { ObjectiveView } from "../types";

const counter = (value: number): ObjectiveView => ({
  id: "priest",
  label: "Priest",
  kind: "counter",
  value,
  target: 8,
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
  test("shows each material's source and note", () => {
    render(StageDetailPanel, {
      props: {
        stageLabel: "Atma",
        variantLabel: "BLM",
        objectives: [],
        materials: [
          {
            groupId: null,
            groupLabel: null,
            costs: [
              {
                label: "Atma of the Lion",
                qty: 1,
                source: "La Noscea - Outer La Noscea - Camp Overlook",
                note: "Complete FATEs while equipped with a zenith relic",
              },
              { label: "poetics", qty: 100, source: null, note: null },
            ],
          },
        ],
        onChange: vi.fn(),
        onClose: vi.fn(),
      },
    });

    expect(screen.getByText("Materials")).toBeInTheDocument();
    expect(screen.getByText("La Noscea - Outer La Noscea - Camp Overlook")).toBeInTheDocument();
    expect(screen.getByText("Complete FATEs while equipped with a zenith relic")).toBeInTheDocument();
  });

  test("hides the materials section when there are none", () => {
    setup(counter(0));
    expect(screen.queryByText("Materials")).not.toBeInTheDocument();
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
