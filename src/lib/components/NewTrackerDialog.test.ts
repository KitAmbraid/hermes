import { expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import NewTrackerDialog from "./NewTrackerDialog.svelte";
import * as api from "../api";

vi.mock("../api", () => ({
  listPacks: vi.fn(async () => [
    { id: "zodiac", name: "Zodiac Weapons", game: "Final Fantasy XIV", version: 1, packType: "variants" },
    { id: "runes", name: "Runewords", game: "Diablo II", version: 1, packType: "variants" },
    { id: "leveling", name: "Leveling", game: "Final Fantasy XIV", version: 1, packType: "variants" },
    { id: "research", name: "Research", game: "Coral Island", version: 1, packType: "kanban" },
  ]),
  getPackVariants: vi.fn(async (packId: string) => (packId === "research" ? [] : [{ id: "pld", label: "PLD" }])),
  createTracker: vi.fn(),
}));

test("packs are grouped under their game", async () => {
  const { container } = render(NewTrackerDialog, { props: { onCreated: vi.fn() } });
  await screen.findByRole("option", { name: "Leveling" });
  const groups = [...container.querySelectorAll("optgroup")];
  expect(groups.map((g) => g.label)).toEqual(["Final Fantasy XIV", "Diablo II", "Coral Island"]);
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

test("kanban pack shows no variant picker and can be created", async () => {
  const onCreated = vi.fn();
  vi.mocked(api.createTracker).mockResolvedValue("t9");
  render(NewTrackerDialog, { props: { onCreated } });
  await screen.findByRole("option", { name: "Research" });
  await fireEvent.input(screen.getByRole("textbox"), { target: { value: "My research" } });
  await fireEvent.change(screen.getByRole("combobox"), { target: { value: "research" } });
  const create = screen.getByRole("button", { name: "Create tracker" });
  await vi.waitFor(() => expect(create).toBeEnabled());
  expect(screen.queryByRole("group", { name: "Variants" })).not.toBeInTheDocument();
  await fireEvent.click(create);
  await vi.waitFor(() => expect(onCreated).toHaveBeenCalledWith("t9"));
  expect(api.createTracker).toHaveBeenCalledWith("research", "My research", []);
});

test("variants pack still needs a variant", async () => {
  render(NewTrackerDialog, { props: { onCreated: vi.fn() } });
  await screen.findByRole("option", { name: "Leveling" });
  await fireEvent.change(screen.getByRole("combobox"), { target: { value: "leveling" } });
  await screen.findByRole("checkbox", { name: "PLD" });
  expect(screen.getByRole("button", { name: "Create tracker" })).toBeDisabled();
});
