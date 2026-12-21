import { describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import PackCard from "./PackCard.svelte";

const entry = {
  status: "loaded" as const,
  fileName: "test-variants.yaml",
  id: "test-variants",
  name: "Zodiac Weapons",
  game: "Final Fantasy XIV",
  version: 1,
  variantCount: 10,
  stageCount: 8,
  trackerCount: 2,
};

function setup(over: Partial<typeof entry> = {}) {
  const handlers = { onRemove: vi.fn(), onUpdate: vi.fn(), onReveal: vi.fn() };
  render(PackCard, { props: { entry: { ...entry, ...over }, ...handlers } });
  return handlers;
}

describe("PackCard", () => {
  test("shows name, version, game, counts and usage", () => {
    setup();
    expect(screen.getByText("Zodiac Weapons")).toBeInTheDocument();
    expect(screen.getByText("v1")).toBeInTheDocument();
    expect(screen.getByText("Loaded")).toBeInTheDocument();
    expect(screen.getByText("Final Fantasy XIV")).toBeInTheDocument();
    expect(screen.getByText("10 variants · 8 stages")).toBeInTheDocument();
    expect(screen.getByText("test-variants · test-variants.yaml")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Used by 2 trackers" })).toHaveAttribute("href", "/");
  });

  test("a pack without variants shows its stage count only", () => {
    setup({ variantCount: 0 });
    expect(screen.getByText("8 stages")).toBeInTheDocument();
  });

  test("hides Used by when no tracker uses the pack", () => {
    setup({ trackerCount: 0 });
    expect(screen.queryByText(/Used by/)).not.toBeInTheDocument();
  });

  test("menu actions call their handlers", async () => {
    const h = setup();
    await fireEvent.click(screen.getByRole("button", { name: "More actions for Zodiac Weapons" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Show file in folder" }));
    expect(h.onReveal).toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "More actions for Zodiac Weapons" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Update from file…" }));
    expect(h.onUpdate).toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "More actions for Zodiac Weapons" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Remove pack…" }));
    expect(h.onRemove).toHaveBeenCalled();
  });
});
