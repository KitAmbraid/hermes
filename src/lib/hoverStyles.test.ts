// The project has no Node type definitions; this test only needs readFileSync.
// @ts-expect-error -- node:fs has no types here
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

// Some webviews drop a `color-mix()` declaration, and a dropped hover
// background lets the generic grey hover win: coloured buttons look
// transparent. Hover colours must be plain tokens.

// Read as text from disk (Vitest blanks .css imports, even with ?raw). Paths
// are relative to the repo root, where Vitest runs.
const read = (path: string): string => readFileSync(path, "utf8");

const files = ["src/app.css", "src/routes/packs/+page.svelte", "src/lib/components/DialogShell.svelte"];

/** Every `selector { body }` rule whose selector has `:hover`. */
function hoverRules(css: string): { selector: string; body: string }[] {
  const rules = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)];
  return rules
    .map(([, selector, body]) => ({ selector: selector.trim(), body }))
    .filter((r) => r.selector.includes(":hover"));
}

test("app.css defines the accent and danger hover tokens", () => {
  const css = read("src/app.css");
  expect(css).toContain("--hm-accent-hover: #75dac1;");
  expect(css).toContain("--hm-danger-hover: #ff9c9c;");
});

test.each(files)("no :hover rule in %s uses color-mix", (path) => {
  const offenders = hoverRules(read(path)).filter((r) => r.body.includes("color-mix("));
  expect(offenders.map((r) => r.selector)).toEqual([]);
});

test("the Packs page primary button sets its own hover border", () => {
  const rule = hoverRules(read("src/routes/packs/+page.svelte")).find((r) =>
    r.selector.includes(".btn.primary:hover"),
  );
  expect(rule?.body).toContain("border-color: var(--hm-accent-hover)");
  expect(rule?.body).toContain("background: var(--hm-accent-hover)");
});
