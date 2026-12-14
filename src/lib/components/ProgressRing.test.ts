import { expect, test } from "vitest";
import { render, screen } from "@testing-library/svelte";
import ProgressRing from "./ProgressRing.svelte";

test("labels the ring with its percent", () => {
  render(ProgressRing, { percent: 34 });
  expect(screen.getByRole("img", { name: "34 percent done" })).toBeTruthy();
});

test("a null percent shows as 0", () => {
  render(ProgressRing, { percent: null });
  expect(screen.getByRole("img", { name: "0 percent done" })).toBeTruthy();
});

test("a percent above 100 is clamped", () => {
  render(ProgressRing, { percent: 140 });
  expect(screen.getByRole("img", { name: "100 percent done" })).toBeTruthy();
});

test("a negative percent is clamped", () => {
  render(ProgressRing, { percent: -5 });
  expect(screen.getByRole("img", { name: "0 percent done" })).toBeTruthy();
});

test("a fractional percent is rounded in the label", () => {
  render(ProgressRing, { percent: 33.6 });
  expect(screen.getByRole("img", { name: "34 percent done" })).toBeTruthy();
});

test("100 percent is marked complete", () => {
  render(ProgressRing, { percent: 100 });
  expect(screen.getByRole("img").getAttribute("data-complete")).toBe("true");
});

test("99 percent is not complete", () => {
  render(ProgressRing, { percent: 99 });
  expect(screen.getByRole("img").getAttribute("data-complete")).not.toBe("true");
});
