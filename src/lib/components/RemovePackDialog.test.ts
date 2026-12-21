import { beforeEach, describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import RemovePackDialog from "./RemovePackDialog.svelte";
import * as api from "$lib/api";
import type { PackEntry, TrackerSummary } from "../types";

vi.mock("$lib/api");

const entry: PackEntry = {
  status: "loaded",
  fileName: "test-variants.yaml",
  id: "test-variants",
  name: "Zodiac Weapons",
  game: "FFXIV",
  version: 1,
  variantCount: 10,
  stageCount: 8,
  trackerCount: 2,
};
const tracker = (id: string, name: string): TrackerSummary => ({
  id,
  packId: "test-variants",
  name,
  createdAt: "",
  variantCount: 3,
  percentDone: 40,
  packMissing: false,
  packType: "variants",
});
const trackers = [tracker("a", "Main"), tracker("b", "Alt")];

function setup(t: TrackerSummary[], e: PackEntry = entry) {
  const onDone = vi.fn();
  render(RemovePackDialog, { props: { entry: e, trackers: t, onDone, onCancel: vi.fn() } });
  return onDone;
}

beforeEach(() => vi.resetAllMocks());

describe("RemovePackDialog", () => {
  test("a pack without trackers says the file moves to the trash", async () => {
    vi.mocked(api.removePack).mockResolvedValue();
    const onDone = setup([]);
    expect(screen.getByRole("alertdialog", { name: "Remove Zodiac Weapons?" })).toBeInTheDocument();
    expect(screen.getByText("The file moves to your system trash.")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Remove pack" }));
    expect(api.removePack).toHaveBeenCalledWith("test-variants", false, false);
    await vi.waitFor(() => expect(onDone).toHaveBeenCalled());
  });

  test("with trackers it defaults to keep, and choosing delete changes the button and the call", async () => {
    vi.mocked(api.removePack).mockResolvedValue();
    const onDone = setup(trackers);
    expect(screen.getByText("2 trackers are built from this pack. Choose what happens to them.")).toBeInTheDocument();
    expect(screen.getAllByText("3 variants · 40% done")).toHaveLength(2);
    expect(screen.getByRole("radio", { name: /Keep the trackers/ })).toBeChecked();
    expect(screen.getByRole("button", { name: "Remove pack" })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole("radio", { name: /Delete the 2 trackers too/ }));
    await fireEvent.click(screen.getByRole("button", { name: "Remove pack and 2 trackers" }));
    expect(api.removePack).toHaveBeenCalledWith("test-variants", true, false);
    await vi.waitFor(() => expect(onDone).toHaveBeenCalled());
  });

  test("trash_unavailable asks to delete permanently, then retries with permanent", async () => {
    vi.mocked(api.removePack).mockRejectedValueOnce("trash_unavailable").mockResolvedValueOnce();
    const onDone = setup(trackers);
    await fireEvent.click(screen.getByRole("button", { name: "Remove pack" }));
    expect(
      await screen.findByText("Hermes couldn't move the file to the trash. Delete it permanently instead?"),
    ).toBeInTheDocument();
    expect(onDone).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "Delete permanently" }));
    expect(api.removePack).toHaveBeenLastCalledWith("test-variants", false, true);
    await vi.waitFor(() => expect(onDone).toHaveBeenCalled());
  });

  test("a failed file uses its file name and removeFailedFile", async () => {
    vi.mocked(api.removeFailedFile).mockResolvedValue();
    const onDone = setup([], { status: "failed", fileName: "broken.yaml", problems: [], declaredId: null });
    expect(screen.getByRole("alertdialog", { name: "Remove broken.yaml?" })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Remove pack" }));
    expect(api.removeFailedFile).toHaveBeenCalledWith("broken.yaml", false);
    await vi.waitFor(() => expect(onDone).toHaveBeenCalled());
  });
});
