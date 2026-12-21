import { describe, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/svelte";
import AppHeader from "./AppHeader.svelte";
import type { TrackerView } from "../types";

const current = vi.hoisted(() => ({ pathname: "/" }));
vi.mock("$app/state", () => ({
  page: {
    get url() {
      return { pathname: current.pathname };
    },
  },
}));

const view: TrackerView = {
  id: "t1",
  packId: "test-variants",
  packType: "variants",
  notes: {},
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
        { variantId: "PLD", locked: false, skipped: false, missing: [], started: false, progress: { done: 5, total: 12 }, objectives: [], openGroups: [] },
        { variantId: "WAR", locked: false, skipped: false, missing: [], started: false, progress: { done: 3, total: 12 }, objectives: [], openGroups: [] },
      ],
      materials: [],
    },
    {
      id: "zenith",
      label: "Zenith",
      locked: true,
      perVariant: [
        { variantId: "PLD", locked: true, skipped: false, missing: [], started: false, progress: { done: 0, total: 3 }, objectives: [], openGroups: [] },
        { variantId: "WAR", locked: true, skipped: false, missing: [], started: false, progress: { done: 0, total: 3 }, objectives: [], openGroups: [] },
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

  test("marks Trackers as the current page on the home route", () => {
    current.pathname = "/";
    render(AppHeader);
    expect(screen.getByRole("link", { name: "Trackers" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("link", { name: "Packs" })).not.toHaveAttribute("aria-current");
  });

  test("marks Packs as the current page on the packs route", () => {
    current.pathname = "/packs";
    render(AppHeader);
    expect(screen.getByRole("link", { name: "Packs" })).toHaveAttribute("href", "/packs");
    expect(screen.getByRole("link", { name: "Packs" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("link", { name: "Trackers" })).not.toHaveAttribute("aria-current");
  });
});
