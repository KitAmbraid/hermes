import { describe, expect, test } from "vitest";
import { render, screen } from "@testing-library/svelte";
import AppHeader from "./AppHeader.svelte";
import type { TrackerView } from "../types";

const view: TrackerView = {
  id: "t1",
  packId: "ffxiv-zodiac",
  variants: [
    { id: "PLD", label: "PLD" },
    { id: "WAR", label: "WAR" },
  ],
  stages: [
    {
      id: "relic",
      label: "Relic",
      locked: false,
      perVariant: [
        { variantId: "PLD", locked: false, progress: { done: 5, total: 12 }, objectives: [] },
        { variantId: "WAR", locked: false, progress: { done: 3, total: 12 }, objectives: [] },
      ],
      materials: [],
    },
    {
      id: "zenith",
      label: "Zenith",
      locked: true,
      perVariant: [
        { variantId: "PLD", locked: true, progress: { done: 0, total: 3 }, objectives: [] },
        { variantId: "WAR", locked: true, progress: { done: 0, total: 3 }, objectives: [] },
      ],
      materials: [],
    },
  ],
};

describe("AppHeader", () => {
  test("shows only the brand when no tracker is open", () => {
    render(AppHeader);
    expect(screen.getByRole("link", { name: "Hermes" })).toHaveAttribute("href", "/");
    expect(screen.queryByText("Overall")).not.toBeInTheDocument();
    expect(screen.queryByText("Tracker")).not.toBeInTheDocument();
  });

  test("shows the tracker name, legend and overall progress for an open tracker", () => {
    render(AppHeader, { props: { title: "My relics", view } });
    expect(screen.getByText("My relics")).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Legend" })).toBeInTheDocument();
    expect(screen.getByText("Overall").nextElementSibling).toHaveTextContent("8 / 30");
  });
});
