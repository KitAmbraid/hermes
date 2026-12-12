import { describe, expect, test, vi, beforeEach } from "vitest";
import { createPackFlow } from "./packFlow.svelte";
import * as api from "$lib/api";
import type { AddPreview, PackDetails, PackChange } from "./types";

vi.mock("$lib/api");

const file = { fileName: "zodiac.yaml", sizeBytes: 10, folder: "~/Downloads" };
const details = (version: number): PackDetails => ({
  id: "zodiac",
  name: "Zodiac Weapons",
  game: "FFXIV",
  version,
  stageNames: ["Relic"],
  variantIds: ["PLD"],
});
const diff = {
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
const newPreview: AddPreview = {
  status: "new",
  token: "t1",
  file,
  pack: details(1),
  trackersWaiting: 0,
  lookalike: null,
};
const updatePreview: AddPreview = {
  status: "update",
  token: "t2",
  file,
  installed: details(1),
  incoming: details(2),
  diff,
  trackerCount: 1,
  versionNotNewer: false,
  lookalike: null,
};
const change = (name: string, kind: PackChange["kind"] = "changed"): PackChange => ({
  packId: "x",
  name,
  fileName: "x.yaml",
  kind,
  trackerCount: 0,
  diff: null,
  problems: [],
  needsConfirm: false,
});

beforeEach(() => {
  vi.resetAllMocks();
});

describe("add", () => {
  test("invalid opens the error dialog", async () => {
    vi.mocked(api.previewAdd).mockResolvedValue({
      status: "invalid",
      fileName: "a.yaml",
      problems: [],
    });
    const flow = createPackFlow(() => {});
    await flow.add("/a.yaml");
    expect(flow.dialog).toEqual({ kind: "error", fileName: "a.yaml", problems: [] });
  });

  test("new opens review, update opens update", async () => {
    const flow = createPackFlow(() => {});
    vi.mocked(api.previewAdd).mockResolvedValue(newPreview);
    await flow.add("/a.yaml");
    expect(flow.dialog?.kind).toBe("review");
    vi.mocked(api.previewAdd).mockResolvedValue(updatePreview);
    await flow.add("/a.yaml");
    expect(flow.dialog?.kind).toBe("update");
  });

  test("inFolder reloads", async () => {
    vi.mocked(api.previewAdd).mockResolvedValue({ status: "inFolder" });
    vi.mocked(api.reloadPacks).mockResolvedValue({ status: "applied", changes: [] });
    const flow = createPackFlow(() => {});
    await flow.add("/packs/a.yaml");
    expect(api.reloadPacks).toHaveBeenCalled();
    expect(flow.notice).toBe("Reloaded. Nothing changed.");
  });
});

describe("reload", () => {
  test("applied sets the notice and calls onChanged", async () => {
    vi.mocked(api.reloadPacks).mockResolvedValue({
      status: "applied",
      changes: [change("A"), change("B")],
    });
    const onChanged = vi.fn();
    const flow = createPackFlow(onChanged);
    await flow.reload();
    expect(onChanged).toHaveBeenCalled();
    expect(flow.notice).toBe("Reloaded: A, B changed.");
  });

  test("applied names changes that couldn't load separately", async () => {
    const flow = createPackFlow(() => {});
    vi.mocked(api.reloadPacks).mockResolvedValue({
      status: "applied",
      changes: [change("A"), change("B", "broken"), change("c.yaml", "failed")],
    });
    await flow.reload();
    expect(flow.notice).toBe("Reloaded: A changed. B, c.yaml couldn't load.");
    vi.mocked(api.reloadPacks).mockResolvedValue({
      status: "applied",
      changes: [change("bad.yaml", "failed")],
    });
    await flow.reload();
    expect(flow.notice).toBe("Reloaded: bad.yaml couldn't load.");
  });

  test("needsConfirm opens the reload dialog", async () => {
    vi.mocked(api.reloadPacks).mockResolvedValue({
      status: "needsConfirm",
      token: "r1",
      changes: [change("A")],
    });
    const flow = createPackFlow(() => {});
    await flow.reload();
    expect(flow.dialog).toEqual({ kind: "reload", token: "r1", changes: [change("A")] });
  });
});

describe("confirm", () => {
  test("success closes the dialog and sets the notice", async () => {
    vi.mocked(api.previewAdd).mockResolvedValue(updatePreview);
    vi.mocked(api.applyPending).mockResolvedValue();
    const onChanged = vi.fn();
    const flow = createPackFlow(onChanged);
    await flow.add("/a.yaml");
    await flow.confirm();
    expect(api.applyPending).toHaveBeenCalledWith("t2");
    expect(flow.dialog).toBeNull();
    expect(onChanged).toHaveBeenCalled();
    expect(flow.notice).toBe("Updated Zodiac Weapons to v2");
  });

  test("stale re-runs the preview with the same path", async () => {
    vi.mocked(api.previewAdd).mockResolvedValue(newPreview);
    vi.mocked(api.applyPending).mockRejectedValue("stale");
    const flow = createPackFlow(() => {});
    await flow.add("/a.yaml");
    await flow.confirm();
    expect(api.previewAdd).toHaveBeenCalledTimes(2);
    expect(api.previewAdd).toHaveBeenLastCalledWith("/a.yaml");
    expect(flow.staleNote).toBe(true);
    expect(flow.dialog?.kind).toBe("review");
  });

  test("other errors become the notice", async () => {
    vi.mocked(api.previewAdd).mockResolvedValue(newPreview);
    vi.mocked(api.applyPending).mockRejectedValue("disk full");
    const flow = createPackFlow(() => {});
    await flow.add("/a.yaml");
    await flow.confirm();
    expect(flow.dialog).toBeNull();
    expect(flow.notice).toBe("disk full");
  });
});

test("cancel calls cancelPending and closes the dialog", async () => {
  vi.mocked(api.previewAdd).mockResolvedValue(newPreview);
  vi.mocked(api.cancelPending).mockResolvedValue();
  const flow = createPackFlow(() => {});
  await flow.add("/a.yaml");
  await flow.cancel();
  expect(api.cancelPending).toHaveBeenCalled();
  expect(flow.dialog).toBeNull();
  expect(flow.staleNote).toBe(false);
});

test("calls are ignored while a request is in flight", async () => {
  let release!: () => void;
  vi.mocked(api.reloadPacks).mockImplementation(
    () =>
      new Promise((resolve) => {
        release = () => resolve({ status: "applied", changes: [] });
      }),
  );
  const flow = createPackFlow(() => {});
  const first = flow.reload();
  expect(flow.busy).toBe(true);
  await flow.reload();
  await flow.add("/a.yaml");
  expect(api.reloadPacks).toHaveBeenCalledTimes(1);
  expect(api.previewAdd).not.toHaveBeenCalled();
  release();
  await first;
  expect(flow.busy).toBe(false);
});
