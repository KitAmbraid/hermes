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
  const { container } = render(NewTrackerDialog, { props: { onCreated: vi.fn(), onClose: vi.fn() } });
  await screen.findByRole("option", { name: "Leveling" });
  const groups = [...container.querySelectorAll("optgroup")];
  expect(groups.map((g) => g.label)).toEqual(["Final Fantasy XIV", "Diablo II", "Coral Island"]);
  expect([...groups[0].querySelectorAll("option")].map((o) => o.textContent)).toEqual([
    "Zodiac Weapons",
    "Leveling",
  ]);
});

test("choosing a grouped pack loads its variants", async () => {
  render(NewTrackerDialog, { props: { onCreated: vi.fn(), onClose: vi.fn() } });
  await screen.findByRole("option", { name: "Leveling" });
  await fireEvent.change(screen.getByRole("combobox"), { target: { value: "leveling" } });
  expect(await screen.findByRole("checkbox", { name: "PLD" })).toBeInTheDocument();
});

test("kanban pack shows no variant picker and can be created", async () => {
  const onCreated = vi.fn();
  vi.mocked(api.createTracker).mockResolvedValue("t9");
  render(NewTrackerDialog, { props: { onCreated, onClose: vi.fn() } });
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
  render(NewTrackerDialog, { props: { onCreated: vi.fn(), onClose: vi.fn() } });
  await screen.findByRole("option", { name: "Leveling" });
  await fireEvent.change(screen.getByRole("combobox"), { target: { value: "leveling" } });
  await screen.findByRole("checkbox", { name: "PLD" });
  expect(screen.getByRole("button", { name: "Create tracker" })).toBeDisabled();
});

test("renders as a dialog titled New tracker", async () => {
  render(NewTrackerDialog, { props: { onCreated: vi.fn(), onClose: vi.fn() } });
  const dialog = screen.getByRole("dialog", { name: "New tracker" });
  expect(dialog).toBeInTheDocument();
  expect(screen.getByRole("heading", { name: "New tracker" })).toBeInTheDocument();
});

test("Cancel closes the dialog", async () => {
  const onClose = vi.fn();
  render(NewTrackerDialog, { props: { onCreated: vi.fn(), onClose } });
  await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("Escape closes the dialog", async () => {
  const onClose = vi.fn();
  render(NewTrackerDialog, { props: { onCreated: vi.fn(), onClose } });
  await fireEvent.keyDown(window, { key: "Escape" });
  expect(onClose).toHaveBeenCalledTimes(1);
});

async function createWithName(typed: string | null) {
  vi.mocked(api.createTracker).mockClear();
  vi.mocked(api.createTracker).mockResolvedValue("t1");
  const onCreated = vi.fn();
  render(NewTrackerDialog, { props: { onCreated, onClose: vi.fn() } });
  await screen.findByRole("option", { name: "Research" });
  if (typed !== null) {
    await fireEvent.input(screen.getByLabelText("Name"), { target: { value: typed } });
  }
  await fireEvent.change(screen.getByRole("combobox"), { target: { value: "research" } });
  const create = screen.getByRole("button", { name: "Create tracker" });
  await vi.waitFor(() => expect(create).toBeEnabled());
  await fireEvent.click(create);
  await vi.waitFor(() => expect(onCreated).toHaveBeenCalledWith("t1"));
}

test("an empty name uses the pack name", async () => {
  await createWithName(null);
  expect(api.createTracker).toHaveBeenCalledWith("research", "Research", []);
});

test("a spaces-only name uses the pack name", async () => {
  await createWithName("   ");
  expect(api.createTracker).toHaveBeenCalledWith("research", "Research", []);
});

test("a typed name is trimmed", async () => {
  await createWithName("  My run ");
  expect(api.createTracker).toHaveBeenCalledWith("research", "My run", []);
});

test("the name field is optional", () => {
  render(NewTrackerDialog, { props: { onCreated: vi.fn(), onClose: vi.fn() } });
  const field = screen.getByLabelText("Name");
  expect(field).not.toBeRequired();
  expect(field).toHaveAttribute("placeholder", "Defaults to the pack name");
});
