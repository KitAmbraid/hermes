import { expect, test } from "vitest";
import { problemsAsText } from "./problemsText";

test("formats one line per problem", () => {
  const text = problemsAsText("zodiac.yaml", [
    { message: "Unknown stage", hint: "Check the spelling", line: 12, column: 3, path: "stages[1].requires" },
    { message: "The file has the wrong extension", hint: null, line: 0, column: 0, path: "" },
  ]);
  expect(text).toBe(
    "zodiac.yaml\n- line 12 (stages[1].requires): Unknown stage. Check the spelling\n- The file has the wrong extension.",
  );
});
