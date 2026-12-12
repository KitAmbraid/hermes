import { describe, expect, test } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import ChangeSummary from "./ChangeSummary.svelte";
import type { PackDiff } from "../types";

const empty: PackDiff = {
  stepsAdded: [],
  stepsChanged: [],
  stepsRemoved: [],
  stagesAdded: [],
  stagesRemoved: [],
  variantsAdded: [],
  variantsRemoved: [],
  lockingChanged: [],
  cosmeticChanged: false,
};
const ref = (stage: string, group: string | null, step: string) => ({ stage, group, step });

describe("ChangeSummary", () => {
  test("shows counts with their consequence lines", () => {
    render(ChangeSummary, {
      props: {
        diff: {
          ...empty,
          stepsAdded: [ref("Relic", null, "A"), ref("Relic", null, "B"), ref("Zeta", null, "C")],
          stepsChanged: [
            { before: ref("Atma", "G", "old"), after: ref("Atma", "G", "new"), targetBefore: 5, targetAfter: 8 },
          ],
          stepsRemoved: [ref("Nexus", null, "Gone")],
          stagesAdded: ["Zeta"],
          variantsRemoved: ["PLD", "WAR"],
          lockingChanged: ["Novus"],
        },
      },
    });
    expect(screen.getByText("3 steps added")).toBeInTheDocument();
    expect(screen.getByText("Start at 0 in every tracker")).toBeInTheDocument();
    expect(screen.getByText("1 steps renamed or re-targeted")).toBeInTheDocument();
    expect(screen.getByText("Progress kept, capped at new target")).toBeInTheDocument();
    expect(screen.getByText("1 steps removed")).toBeInTheDocument();
    expect(screen.getByText("Progress on them is hidden, not deleted")).toBeInTheDocument();
    expect(screen.getByText("Stages added: Zeta")).toBeInTheDocument();
    expect(screen.getByText("Variants removed: PLD, WAR")).toBeInTheDocument();
    expect(screen.getByText("Unlock rules changed: Novus")).toBeInTheDocument();
    expect(screen.queryByText(/Only text/)).not.toBeInTheDocument();
  });

  test("hides rows that are zero", () => {
    render(ChangeSummary, { props: { diff: { ...empty, stepsAdded: [ref("A", null, "x")] } } });
    expect(screen.getByText("1 steps added")).toBeInTheDocument();
    expect(screen.queryByText(/renamed or re-targeted/)).not.toBeInTheDocument();
    expect(screen.queryByText(/steps removed/)).not.toBeInTheDocument();
  });

  test("says so when only cosmetic things changed", () => {
    render(ChangeSummary, { props: { diff: { ...empty, cosmeticChanged: true } } });
    expect(screen.getByText("Only text, notes or costs changed.")).toBeInTheDocument();
    expect(screen.queryByText("See every change")).not.toBeInTheDocument();
  });

  test("says nothing changed for an identical pack", () => {
    render(ChangeSummary, { props: { diff: empty } });
    expect(screen.getByText("Nothing changed.")).toBeInTheDocument();
    expect(screen.queryByText(/Only text/)).not.toBeInTheDocument();
  });

  test("the expander lists each step with its path and target change", async () => {
    render(ChangeSummary, {
      props: {
        diff: {
          ...empty,
          stepsAdded: [ref("Relic", "Quests", "Talk to Ceana")],
          stepsChanged: [
            { before: ref("Atma", null, "Light"), after: ref("Atma", null, "Light"), targetBefore: 5, targetAfter: 8 },
          ],
        },
      },
    });
    expect(screen.queryByText(/Talk to Ceana/)).not.toBeInTheDocument();
    await fireEvent.click(screen.getByText("See every change"));
    expect(screen.getByText("Relic › Quests › Talk to Ceana")).toBeInTheDocument();
    expect(screen.getByText(/Atma › Light/)).toBeInTheDocument();
    expect(screen.getByText("5 → 8")).toBeInTheDocument();
  });
});
