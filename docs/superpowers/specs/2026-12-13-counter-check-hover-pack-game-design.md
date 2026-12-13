# Counter checkbox, gauge merge, Add pack hover, pack game in picker

## Intent

Three small UI fixes, plus a cleanup that the first one exposed:

1. Counter steps get a checkbox, so a counter can be set to done (or reset)
   in one click, the same way check steps work.
2. `gauge` is merged into `counter`. The two were meant to look different
   (a slider or number field for big targets), but that was never built.
   Backend and UI already treat them the same, so having both kinds only
   confuses pack authors.
3. The primary "Add pack" button on the Packs page turns dark when hovered,
   so it looks transparent.
4. The pack picker in the new tracker form shows only pack names. Once there
   are several games, it will be hard to tell packs apart.

## Goals / non-goals / anti-goals

- Goal: one click sets a counter to its target, and one click sets it back
  to 0.
- Goal: there is only one numeric step type, `counter`.
- Goal: the Add pack button stays teal on hover and gets lighter.
- Goal: the picker shows which game each pack belongs to.
- Non-goal: a slider or another input for counters with big targets. The
  stepper's number field can already be typed into.
- Anti-goal: keeping `gauge` for backward compatibility. We are on v0.y.z, so
  breaking changes are acceptable. Packs that still use `type: gauge` will fail
  validation with the usual unknown-type error, and the owner will fix them
  by hand.

## Approaches

- **Checkbox placement:** put it in front of the label, lined up with the
  check-step checkboxes (chosen), or next to the stepper. Putting it in front
  of the label means every row has its checkbox in the same column.
- **Gauge:** drop it outright (chosen), or keep it as a serde alias of
  `counter`. The alias was rejected because the user prefers a clean break
  while the version is still 0.y.z.
- **Game in picker:** use `<optgroup>` per game (chosen), or write
  "Pack — Game" on every line. Groups avoid repeating the game name on each
  line as more packs are added.

## Design

### 1. Counter checkbox (`src/lib/components/StageDetailPanel.svelte`)

- Counter rows get the same styled checkbox as check rows, in front of the
  label. The stepper stays on the right.
- The box is ticked when `value >= target`. Ticking it calls
  `onChange(objective, target)`, and unticking it calls `onChange(objective, 0)`.
  A partly done counter (for example 3/8) shows as unticked, and ticking it
  jumps to 8.
- It needs its own id and accessible name (for example "Complete
  {label}"), separate from the stepper's number input. That input keeps
  `inputId` and its label.
- Tests: ticking sets the value to target, unticking sets 0, and a partly
  done counter shows as unticked.

### 2. Merge gauge into counter

- `src-tauri/src/pack.rs`: remove `ObjectiveKind::Gauge`.
- `src-tauri/src/view.rs`, `src-tauri/src/commands.rs`: remove the `Gauge`
  match arms.
- `src-tauri/src/validate.rs`: `STEP_TYPES` becomes `["check", "counter"]`,
  the hint becomes "Known types: check, counter.", and the missing-target
  hint becomes "Counter steps need a target: how many to reach." Update the
  tests that assert these strings.
- `src/lib/types.ts`: `ObjectiveKind = "check" | "counter"`.
- `packs/ffxiv-zodiac.yaml`: change all 13 `type: gauge` to `type: counter`.
- Test: a pack with `type: gauge` fails validation as an unknown type.
- Unchanged: DB schema (it stores values, not kinds) and diff logic.

### 3. Add pack hover (`src/routes/packs/+page.svelte`)

- `.btn:hover:not(:disabled)` is more specific than `.btn.primary`, so it
  replaces the teal background. Add a
  `.btn.primary:hover:not(:disabled)` rule with
  `background: color-mix(in srgb, var(--hm-accent) 85%, white)`, matching
  `button[type="submit"]:hover` in `app.css`.
- No test (CSS only). Check it by eye.

### 4. Pack game in picker (`src/lib/components/NewTrackerDialog.svelte`)

- Group `packs` by `game` (already on `PackSummary`, so no backend change)
  and render one `<optgroup label={game}>` per game with its packs as
  options. Games keep the order in which they first appear in the list.
- Test: options appear under their game's group.

## Left to the builder

- The exact checkbox markup and CSS sharing between check and counter rows.
- The grouping helper's shape.
