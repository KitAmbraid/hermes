# Counter checkbox, gauge merge, Add pack hover, pack game in picker — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Merge `gauge` into `counter`, give counter rows a done/reset checkbox, fix the Add pack hover colour, and group the pack picker by game.

**Architecture:** One backend enum change (`ObjectiveKind` loses `Gauge`) and three frontend tweaks in Svelte components. No DB or API changes.

**Tech Stack:** Rust (Tauri, serde), Svelte 5 runes, Vitest + @testing-library/svelte.

**Spec:** `docs/superpowers/specs/2026-12-13-counter-check-hover-pack-game-design.md`

## Global Constraints

- No backward-compat alias for `gauge`: a pack with `type: gauge` must fail as an unknown step type.
- Run `cargo fmt` in `src-tauri` before every commit.
- Frontend tests: `bun run test`. Type check: `bun run check`. Backend tests: `cargo test` in `src-tauri`.

## Review Focus

- A counter at value > target (possible via typed input before clamping) shows its checkbox ticked; unticking sets 0. Covered by the `>=` rule in Task 2.
- Clicking the counter checkbox must not also trigger the stepper's number input (separate ids, separate labels). Task 2 test asserts the checkbox and the number input are distinct by accessible name.
- Packs from several games, listed interleaved (A, B, A), still put both A packs under one A group. Task 3 test.
- Selecting a pack inside an optgroup still loads its variants. Task 3 test.
- The bundled zodiac pack still validates after the gauge→counter edit. Covered by the existing tests that parse `packs/ffxiv-zodiac.yaml` (Task 1 run).

---

### Task 1: Remove the gauge step type

**Files:**
- Modify: `src-tauri/src/pack.rs:85-89` (enum `ObjectiveKind`)
- Modify: `src-tauri/src/view.rs:144`, `src-tauri/src/commands.rs:266` (drop `| ObjectiveKind::Gauge`)
- Modify: `src-tauri/src/validate.rs:289,374,488,786`
- Modify: `src/lib/types.ts:1`
- Modify: `packs/ffxiv-zodiac.yaml` (13 × `type: gauge` → `type: counter`)

**Interfaces:**
- Produces: `ObjectiveKind` = `Check | Counter` (Rust); `type ObjectiveKind = "check" | "counter"` (TS).

- [ ] **Step 1: Write the failing test** in `validate.rs` tests, next to `unknown_step_type_lists_known_types`, and update that test's expected hint:

```rust
#[test]
fn gauge_step_type_is_rejected() {
    let p = &parse_pack(&minimal().replace("type: check", "type: gauge")).unwrap_err()[0];
    assert_eq!(p.message, r#"Unknown step type "gauge""#);
    assert_eq!(p.hint.as_deref(), Some("Known types: check, counter."));
}
```

Also in `unknown_step_type_lists_known_types`, expect `Some("Known types: check, counter.")`, and in `counter_without_target` (line ~786) expect `Some("Counter steps need a target: how many to reach.")`.

- [ ] **Step 2: Run to verify it fails**

Run: `cd src-tauri && cargo test validate::`
Expected: `gauge_step_type_is_rejected`, `unknown_step_type_lists_known_types` and `counter_without_target` FAIL.

- [ ] **Step 3: Implement**

Remove `Gauge` from the enum and both match arms; `STEP_TYPES = &["check", "counter"]`; the hint at line 289 becomes `"Counter steps need a target: how many to reach."`. Also adjust the condition at line 286 if needed (it reads `kind != Check`, so it stays correct). Change the TS type. In `packs/ffxiv-zodiac.yaml` replace every `type: gauge` with `type: counter` (`sed -i 's/type: gauge/type: counter/' packs/ffxiv-zodiac.yaml`; confirm `grep -c "type: gauge"` is 0).

- [ ] **Step 4: Run all tests**

Run: `cd src-tauri && cargo test` → all PASS. `bun run check` → 0 errors. `grep -rn -i gauge src src-tauri/src packs` → no hits.

- [ ] **Step 5: Commit**

```bash
cd src-tauri && cargo fmt && cd ..
git add src-tauri/src src/lib/types.ts packs/ffxiv-zodiac.yaml
git commit -m "feat!: merge gauge step type into counter"
```

### Task 2: Counter row checkbox

**Files:**
- Modify: `src/lib/components/StageDetailPanel.svelte` (counter branch of `objectiveRow` snippet, styles)
- Test: `src/lib/components/StageDetailPanel.test.ts`

**Interfaces:**
- Consumes: `ObjectiveView` with `kind: "counter"`, `target: number` (validator guarantees non-null for counters).
- Produces: a checkbox with accessible name `Complete {label}`, id `${inputId}-done`. The stepper's number input keeps `inputId` and the label element.

- [ ] **Step 1: Write the failing tests** in a new `describe("StageDetailPanel counter checkbox", ...)` using the existing `counter(value)` / `setup()` helpers (target 8, label "Priest"):

```ts
test("ticking sets the counter to its target", async () => {
  const onChange = setup(counter(3));
  const box = screen.getByRole("checkbox", { name: "Complete Priest" });
  expect(box).not.toBeChecked();
  await fireEvent.click(box);
  expect(onChange).toHaveBeenCalledWith(expect.objectContaining({ id: "priest" }), 8);
});

test("unticking resets the counter to 0", async () => {
  const onChange = setup(counter(8));
  const box = screen.getByRole("checkbox", { name: "Complete Priest" });
  expect(box).toBeChecked();
  await fireEvent.click(box);
  expect(onChange).toHaveBeenCalledWith(expect.objectContaining({ id: "priest" }), 0);
});

test("a counter past its target shows ticked", () => {
  setup(counter(9));
  expect(screen.getByRole("checkbox", { name: "Complete Priest" })).toBeChecked();
});

test("the checkbox and the number field are separate controls", () => {
  setup(counter(3));
  expect(screen.getByRole("spinbutton", { name: "Priest" })).toHaveValue(3);
});
```

- [ ] **Step 2: Run to verify they fail**

Run: `bun run test src/lib/components/StageDetailPanel.test.ts`
Expected: the first three FAIL (no checkbox found); the fourth may already pass.

- [ ] **Step 3: Implement**

In the counter branch, before `<span class="text">`, add an `<input type="checkbox" id="{inputId}-done" aria-label="Complete {objective.label}" checked={objective.value >= objective.target!}>` whose `onchange` calls `onChange(objective, checked ? objective.target! : 0)`. Reuse the check-row checkbox look: move the `.check input` rules to a shared class (e.g. `.box`) applied to both checkboxes, and wrap checkbox + text in a flex container so the counter row lines up with check rows (checkbox at the left edge, 12px gap).

- [ ] **Step 4: Run tests**

Run: `bun run test` → all PASS. `bun run check` → 0 errors.

- [ ] **Step 5: Commit**

```bash
git add src/lib/components/StageDetailPanel.svelte src/lib/components/StageDetailPanel.test.ts
git commit -m "feat: checkbox on counter steps sets them done or resets them"
```

### Task 3: Group the pack picker by game

**Files:**
- Modify: `src/lib/components/NewTrackerDialog.svelte`
- Create: `src/lib/components/NewTrackerDialog.test.ts`

**Interfaces:**
- Consumes: `listPacks(): Promise<PackSummary[]>`, `getPackVariants(packId: string): Promise<VariantOption[]>` from `../api` (mock with `vi.mock("../api", ...)`).
- Produces: `<optgroup label={game}>` per game, games in first-appearance order, packs in list order within each group.

- [ ] **Step 1: Write the failing tests**

```ts
vi.mock("../api", () => ({
  listPacks: vi.fn(async () => [
    { id: "zodiac", name: "Zodiac Weapons", game: "Final Fantasy XIV", version: 1 },
    { id: "runes", name: "Runewords", game: "Diablo II", version: 1 },
    { id: "leveling", name: "Leveling", game: "Final Fantasy XIV", version: 1 },
  ]),
  getPackVariants: vi.fn(async () => [{ id: "pld", label: "PLD" }]),
  createTracker: vi.fn(),
}));

test("packs are grouped under their game", async () => {
  const { container } = render(NewTrackerDialog, { props: { onCreated: vi.fn() } });
  await screen.findByRole("option", { name: "Leveling" });
  const groups = [...container.querySelectorAll("optgroup")];
  expect(groups.map((g) => g.label)).toEqual(["Final Fantasy XIV", "Diablo II"]);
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
```
- [ ] **Step 2: Run to verify they fail**

Run: `bun run test src/lib/components/NewTrackerDialog.test.ts`
Expected: first test FAILS (no optgroups); second may pass.

- [ ] **Step 3: Implement**

Add a `$derived` `groups: { game: string; packs: PackSummary[] }[]` built by walking `packs` with a `Map<string, PackSummary[]>` (insertion order gives first-appearance order). Render `{#each groups as group (group.game)}<optgroup label={group.game}>…options…</optgroup>{/each}`; keep the disabled "Choose a pack" option outside the groups.

- [ ] **Step 4: Run tests**

Run: `bun run test` → all PASS. `bun run check` → 0 errors.

- [ ] **Step 5: Commit**

```bash
git add src/lib/components/NewTrackerDialog.svelte src/lib/components/NewTrackerDialog.test.ts
git commit -m "feat: group the pack picker by game"
```

### Task 4: Add pack hover colour

**Files:**
- Modify: `src/routes/packs/+page.svelte` (styles, after `.btn.primary` ~line 244)

- [ ] **Step 1: Add the rule**

```css
.btn.primary:hover:not(:disabled) {
  background: color-mix(in srgb, var(--hm-accent) 85%, white);
}
```

- [ ] **Step 2: Verify**

Run: `bun run check` → 0 errors. Then in `bun run tauri dev`, hover Add pack on the Packs page: it stays teal and gets lighter; text stays readable.

- [ ] **Step 3: Commit**

```bash
git add src/routes/packs/+page.svelte
git commit -m "fix: keep Add pack teal on hover"
```
