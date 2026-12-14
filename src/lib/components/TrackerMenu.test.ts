import { expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import TrackerMenu from "./TrackerMenu.svelte";

function setup() {
  const onDelete = vi.fn();
  render(TrackerMenu, { trackerName: "Zodiac", onDelete });
  const button = screen.getByRole("button", { name: "Actions for Zodiac" });
  return { onDelete, button };
}

test("the menu is closed until the button is clicked", async () => {
  const { button } = setup();
  expect(screen.queryByRole("menu")).toBeNull();
  expect(button.getAttribute("aria-haspopup")).toBe("menu");
  expect(button.getAttribute("aria-expanded")).toBe("false");
  await fireEvent.click(button);
  expect(screen.getByRole("menuitem", { name: "Delete tracker…" })).toBeTruthy();
  expect(button.getAttribute("aria-expanded")).toBe("true");
});

test("choosing Delete calls onDelete once and closes the menu", async () => {
  const { button, onDelete } = setup();
  await fireEvent.click(button);
  await fireEvent.click(screen.getByRole("menuitem", { name: "Delete tracker…" }));
  expect(onDelete).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("menu")).toBeNull();
});

test("Escape closes the menu and returns focus to the button", async () => {
  const { button } = setup();
  await fireEvent.click(button);
  await fireEvent.keyDown(screen.getByRole("menuitem", { name: "Delete tracker…" }), { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(button);
});

test("clicking outside closes the menu", async () => {
  const { button } = setup();
  await fireEvent.click(button);
  await fireEvent.pointerDown(document.body);
  expect(screen.queryByRole("menu")).toBeNull();
});

test("opening the menu focuses its first item", async () => {
  const { button } = setup();
  await fireEvent.click(button);
  expect(document.activeElement).toBe(screen.getByRole("menuitem", { name: "Delete tracker…" }));
});
