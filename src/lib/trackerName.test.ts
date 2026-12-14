import { expect, test } from "vitest";
import { resolveTrackerName } from "./trackerName";

test("a typed name is trimmed", () => {
  expect(resolveTrackerName("  My run ", "Zodiac Weapons")).toBe("My run");
});

test("an empty name becomes the pack name", () => {
  expect(resolveTrackerName("", "Zodiac Weapons")).toBe("Zodiac Weapons");
});

test("a spaces-only name becomes the pack name", () => {
  expect(resolveTrackerName("   ", "Zodiac Weapons")).toBe("Zodiac Weapons");
});
