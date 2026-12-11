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
