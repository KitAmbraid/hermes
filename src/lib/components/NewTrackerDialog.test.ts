import { expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import NewTrackerDialog from "./NewTrackerDialog.svelte";

vi.mock("../api", () => ({
  listPacks: vi.fn(async () => [
    { id: "zodiac", name: "Zodiac Weapons", game: "Final Fantasy XIV", version: 1 },
    { id: "runes", name: "Runewords", game: "Diablo II", version: 1 },
    { id: "leveling", name: "Leveling", game: "Final Fantasy XIV", version: 1 },
  ]),
  getPackVariants: vi.fn(async () => [{ id: "pld", label: "PLD" }]),
  createTracker: vi.fn(),
}));

test("packs are grouped under their game", async () => {
  const { container } = render(NewTrackerDialog, { props: { onCreated: vi.fn() } });
  await screen.findByRole("option", { name: "Leveling" });
  const groups = [...container.querySelectorAll("optgroup")];
  expect(groups.map((g) => g.label)).toEqual(["Final Fantasy XIV", "Diablo II"]);
  expect([...groups[0].querySelectorAll("option")].map((o) => o.textContent)).toEqual([
    "Zodiac Weapons",
    "Leveling",
  ]);
});

test("choosing a grouped pack loads its variants", async () => {
  render(NewTrackerDialog, { props: { onCreated: vi.fn() } });
  await screen.findByRole("option", { name: "Leveling" });
  await fireEvent.change(screen.getByRole("combobox"), { target: { value: "leveling" } });
  expect(await screen.findByRole("checkbox", { name: "PLD" })).toBeInTheDocument();
});
