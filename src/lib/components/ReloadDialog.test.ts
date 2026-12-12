import { describe, expect, test } from "vitest";
import { render, screen } from "@testing-library/svelte";
import ReloadDialog from "./ReloadDialog.svelte";
import type { PackChange } from "../types";

const base = { busy: false, staleNote: false, onConfirm: () => {}, onCancel: () => {} };

describe("ReloadDialog", () => {
  test("renders the pinned stale note only when staleNote is true", () => {
    const { unmount } = render(ReloadDialog, { props: { ...base, changes: [], staleNote: true } });
    expect(screen.getByText("The files changed since you looked; here's the latest.")).toBeInTheDocument();
    unmount();
    render(ReloadDialog, { props: { ...base, changes: [] } });
    expect(screen.queryByText(/The files changed/)).not.toBeInTheDocument();
  });

  test("a broken change lists why the file fails", () => {
    const change: PackChange = {
      packId: "z",
      name: "Zodiac",
      fileName: "z.yaml",
      kind: "broken",
      trackerCount: 2,
      diff: null,
      problems: [{ message: "unknown field", hint: null, line: 4, column: 3, path: "stages[0]" }],
      needsConfirm: true,
    };
    render(ReloadDialog, { props: { ...base, changes: [change] } });
    expect(screen.getByText('It no longer loads. 2 trackers will show "pack missing" until it\'s fixed.')).toBeInTheDocument();
    expect(screen.getByText("line 4 · stages[0]")).toBeInTheDocument();
  });
});
