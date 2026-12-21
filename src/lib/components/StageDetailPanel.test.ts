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
        openGroups: ["skyfire_i", "skyfire_ii"],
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

  test("a group's count weighs a counter by its target", () => {
    render(StageDetailPanel, {
      props: {
        stageLabel: "Animus",
        variantLabel: "BLM",
        objectives: [
          check("a1", "skyfire_i", "Skyfire I", 1),
          { ...counter(2), id: "a2", target: 3, groupId: "skyfire_i", groupLabel: "Skyfire I" },
        ],
        onChange: vi.fn(),
        onClose: vi.fn(),
      },
    });

    const header = screen.getByRole("heading", { name: "Skyfire I" }).closest("header")!;
    expect(header.querySelector(".count")?.textContent?.replace(/\s+/g, " ").trim()).toBe("3 / 4");
  });
});

describe("StageDetailPanel collapsible groups", () => {
  const step = (id: string, groupId: string | null, value = 0): ObjectiveView => ({
    id,
    label: id,
    kind: "check",
    value,
    target: null,
    source: null,
    note: null,
    costs: [],
    groupId,
    groupLabel: groupId ? `Book ${groupId}` : null,
  });

  function renderGroups(over: Record<string, unknown> = {}) {
    const onGroupToggle = vi.fn();
    const onCompleteGroup = vi.fn();
    render(StageDetailPanel, {
      props: {
        stageLabel: "Animus",
        variantLabel: "BLM",
        objectives: [step("before", null), step("a1", "g1"), step("a2", "g1"), step("after", null)],
        materials: [{ groupId: "g1", groupLabel: "Book g1", costs: [{ label: "poetics", qty: 100 }] }],
        onChange: vi.fn(),
        onClose: vi.fn(),
        onGroupToggle,
        onCompleteGroup,
        ...over,
      },
    });
    return { onGroupToggle, onCompleteGroup };
  }

  test("a group starts closed: heading shown, steps and materials hidden", () => {
    renderGroups();
    const group = within(screen.getByRole("region", { name: "Book g1" }));
    expect(group.getByRole("button", { name: "Book g1" })).toHaveAttribute("aria-expanded", "false");
    expect(group.queryByLabelText("a1")).not.toBeInTheDocument();
    expect(group.queryByText("poetics")).not.toBeInTheDocument();
    expect(group.getByText("0")).toBeInTheDocument();
  });

  test("a group listed in openGroups shows its steps", () => {
    renderGroups({ openGroups: ["g1"] });
    const group = within(screen.getByRole("region", { name: "Book g1" }));
    expect(group.getByRole("button", { name: "Book g1" })).toHaveAttribute("aria-expanded", "true");
    expect(group.getByLabelText("a1")).toBeInTheDocument();
    expect(group.getByText("poetics")).toBeInTheDocument();
  });

  test("clicking the heading asks to open, and to close an open group", async () => {
    const closed = renderGroups();
    await fireEvent.click(screen.getByRole("button", { name: "Book g1" }));
    expect(closed.onGroupToggle).toHaveBeenCalledWith("g1", true);
  });

  test("clicking an open group's heading asks to close it", async () => {
    const open = renderGroups({ openGroups: ["g1"] });
    await fireEvent.click(screen.getByRole("button", { name: "Book g1" }));
    expect(open.onGroupToggle).toHaveBeenCalledWith("g1", false);
  });

  test("toggling still works on a read-only stage", async () => {
    const { onGroupToggle } = renderGroups({ readOnly: true });
    const toggle = screen.getByRole("button", { name: "Book g1" });
    expect(toggle).toBeEnabled();
    await fireEvent.click(toggle);
    expect(onGroupToggle).toHaveBeenCalledWith("g1", true);
  });

  test("a group's mark all done completes that group without toggling it", async () => {
    const { onGroupToggle, onCompleteGroup } = renderGroups();
    const group = within(screen.getByRole("region", { name: "Book g1" }));
    await fireEvent.click(group.getByRole("button", { name: "Mark all done" }));
    expect(onCompleteGroup).toHaveBeenCalledWith("g1");
    expect(onGroupToggle).not.toHaveBeenCalled();
  });

  test("a group's mark all done is disabled when the group is complete", () => {
    renderGroups({ objectives: [step("a1", "g1", 1)] });
    const group = within(screen.getByRole("region", { name: "Book g1" }));
    expect(group.getByRole("button", { name: "Mark all done" })).toBeDisabled();
  });

  test("a group's mark all done is disabled on a read-only stage", () => {
    renderGroups({ readOnly: true });
    const group = within(screen.getByRole("region", { name: "Book g1" }));
    expect(group.getByRole("button", { name: "Mark all done" })).toBeDisabled();
  });

  test("steps after a group show after it", () => {
    renderGroups({ openGroups: ["g1"] });
    const before = screen.getByLabelText("before");
    const region = screen.getByRole("region", { name: "Book g1" });
    const after = screen.getByLabelText("after");
    expect(before.compareDocumentPosition(region) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(region.compareDocumentPosition(after) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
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

describe("StageDetailPanel note", () => {
  function setupNote(note = "", extra: Record<string, unknown> = {}) {
    const onNoteChange = vi.fn();
    const onClose = vi.fn();
    const onChange = vi.fn();
    render(StageDetailPanel, {
      props: {
        stageLabel: "Silver Pickaxe",
        variantLabel: "",
        objectives: [counter(1)],
        note,
        onNoteChange,
        onChange,
        onClose,
        ...extra,
      },
    });
    return { onNoteChange, onClose, onChange, box: screen.getByRole("textbox", { name: "Note" }) };
  }

  test("shows the note and reports edits on blur", async () => {
    const { onNoteChange, box } = setupNote("chest 1");
    expect(box).toHaveValue("chest 1");
    await fireEvent.input(box, { target: { value: "chest 2" } });
    await fireEvent.blur(box);
    expect(onNoteChange).toHaveBeenCalledTimes(1);
    expect(onNoteChange).toHaveBeenCalledWith("chest 2");
  });

  test("note_saves_on_close", async () => {
    const { onNoteChange, onClose, box } = setupNote();
    await fireEvent.input(box, { target: { value: "by the door" } });
    await fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onNoteChange).toHaveBeenCalledWith("by the door");
    expect(onClose).toHaveBeenCalled();
    expect(onNoteChange.mock.invocationCallOrder[0]).toBeLessThan(onClose.mock.invocationCallOrder[0]);
  });

  test("debounces while typing", async () => {
    vi.useFakeTimers();
    try {
      const { onNoteChange, box } = setupNote();
      await fireEvent.input(box, { target: { value: "c" } });
      await fireEvent.input(box, { target: { value: "ch" } });
      await fireEvent.input(box, { target: { value: "chest" } });
      vi.advanceTimersByTime(499);
      expect(onNoteChange).not.toHaveBeenCalled();
      vi.advanceTimersByTime(1);
      expect(onNoteChange).toHaveBeenCalledTimes(1);
      expect(onNoteChange).toHaveBeenCalledWith("chest");
    } finally {
      vi.useRealTimers();
    }
  });

  test("unchanged text is not saved again", async () => {
    const { onNoteChange, box } = setupNote("chest 1");
    await fireEvent.blur(box);
    expect(onNoteChange).not.toHaveBeenCalled();
  });

  test("read-only disables steps but not the note", () => {
    const { box } = setupNote("", { readOnly: true });
    expect(screen.getByRole("checkbox", { name: "Complete Priest" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Increase Priest" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Decrease Priest" })).toBeDisabled();
    expect(screen.getByRole("spinbutton")).toBeDisabled();
    expect(box).not.toBeDisabled();
  });

  test("read-only disables mark all done", () => {
    setupNote("", { readOnly: true, onCompleteAll: vi.fn(), progress: { done: 0, total: 1 } });
    expect(screen.getByRole("button", { name: "Mark all done" })).toBeDisabled();
  });

  test("no note field without onNoteChange", () => {
    setup(counter(0));
    expect(screen.queryByRole("textbox", { name: "Note" })).not.toBeInTheDocument();
  });

  test("no variant shown when its label is empty", () => {
    setupNote();
    expect(screen.getByRole("heading", { level: 2 })).toHaveTextContent(/^Silver Pickaxe$/);
  });
});
