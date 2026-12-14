import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import Page from "./+page.svelte";
import * as api from "$lib/api";
import type { PackSummary, TrackerSummary } from "$lib/types";

vi.mock("$app/navigation", () => ({ goto: vi.fn() }));

vi.mock("$lib/api", () => ({
  listTrackers: vi.fn(),
  listPacks: vi.fn(),
  listPackEntries: vi.fn(async () => ({ entries: [] })),
  deleteTracker: vi.fn(async () => {}),
  getPackVariants: vi.fn(async () => []),
  createTracker: vi.fn(),
}));

function tracker(id: string, packId: string, extra: Partial<TrackerSummary> = {}): TrackerSummary {
  return {
    id,
    packId,
    name: id,
    createdAt: "2026-01-01",
    variantCount: 1,
    percentDone: 0,
    packMissing: false,
    packType: "kanban",
    ...extra,
  };
}

const packs: PackSummary[] = [
  { id: "zodiac", name: "Zodiac Weapons", game: "Final Fantasy XIV", version: 1, packType: "variants" },
  { id: "runes", name: "Runewords", game: "Diablo II", version: 1, packType: "variants" },
];

const trackers = [
  tracker("Anima run", "zodiac", { percentDone: 34 }),
  tracker("Enigma", "runes", { percentDone: 100 }),
  tracker("Zeta run", "zodiac", { percentDone: 0 }),
  tracker("Lost one", "gone", { packMissing: true, packType: null, percentDone: null }),
];

beforeEach(() => {
  vi.mocked(api.listTrackers).mockResolvedValue(trackers);
  vi.mocked(api.listPacks).mockResolvedValue(packs);
  vi.mocked(api.deleteTracker).mockClear();
});

afterEach(() => {
  vi.restoreAllMocks();
});

test("shows a section per game with counts", async () => {
  render(Page);
  const ff = await screen.findByRole("region", { name: "Final Fantasy XIV" });
  const d2 = screen.getByRole("region", { name: "Diablo II" });
  expect(within(ff).getByText("2")).toBeInTheDocument();
  expect(within(d2).getByText("1")).toBeInTheDocument();
  expect(within(ff).getAllByRole("link").map((a) => a.textContent)).toEqual([
    expect.stringContaining("Anima run"),
    expect.stringContaining("Zeta run"),
  ]);
  expect(within(d2).getByRole("link", { name: /Enigma/ })).toBeInTheDocument();
  const headings = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
  expect(headings).toEqual(["Pack missing", "Diablo II", "Final Fantasy XIV"]);
});

test("a missing-pack tracker is under Pack missing and has an actions menu", async () => {
  render(Page);
  const missing = await screen.findByRole("region", { name: "Pack missing" });
  expect(within(missing).getByText("Lost one")).toBeInTheDocument();
  expect(within(missing).getByRole("button", { name: "Actions for Lost one" })).toBeInTheDocument();
});

test("each row has a ring", async () => {
  render(Page);
  const ff = await screen.findByRole("region", { name: "Final Fantasy XIV" });
  expect(within(ff).getByRole("img", { name: "34 percent done" })).toBeInTheDocument();
  const d2 = screen.getByRole("region", { name: "Diablo II" });
  expect(within(d2).getByRole("img", { name: "100 percent done" })).toBeInTheDocument();
  const missing = screen.getByRole("region", { name: "Pack missing" });
  expect(within(missing).getByRole("img", { name: "0 percent done" })).toBeInTheDocument();
});

async function chooseDelete(name: string) {
  await fireEvent.click(await screen.findByRole("button", { name: `Actions for ${name}` }));
  await fireEvent.click(screen.getByRole("menuitem", { name: "Delete tracker…" }));
}

test("cancelling the delete confirm keeps the tracker", async () => {
  const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
  render(Page);
  await chooseDelete("Enigma");
  expect(confirm).toHaveBeenCalledWith("Delete Enigma? Its progress is gone for good.");
  expect(api.deleteTracker).not.toHaveBeenCalled();
  expect(screen.getByRole("link", { name: /Enigma/ })).toBeInTheDocument();
});

test("confirming the delete removes the tracker and reloads", async () => {
  vi.spyOn(window, "confirm").mockReturnValue(true);
  render(Page);
  await chooseDelete("Enigma");
  await vi.waitFor(() => expect(api.deleteTracker).toHaveBeenCalledWith("Enigma"));
  vi.mocked(api.listTrackers).mockResolvedValue(trackers.filter((t) => t.id !== "Enigma"));
  await vi.waitFor(() => expect(api.listTrackers).toHaveBeenCalledTimes(2));
});

test("New tracker opens the modal and Cancel hides it", async () => {
  render(Page);
  const open = await screen.findByRole("button", { name: "New tracker" });
  await vi.waitFor(() => expect(open).toBeEnabled());
  await fireEvent.click(open);
  expect(screen.getByRole("dialog", { name: "New tracker" })).toBeInTheDocument();
  await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test("no trackers means no section headings", async () => {
  vi.mocked(api.listTrackers).mockResolvedValue([]);
  render(Page);
  await vi.waitFor(() => expect(api.listTrackers).toHaveBeenCalled());
  await screen.findByRole("heading", { name: "Trackers" });
  expect(screen.queryAllByRole("heading", { level: 2 })).toEqual([]);
  expect(screen.queryAllByRole("region")).toEqual([]);
});
