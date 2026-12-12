# Pack Management Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give pack authors a Packs page: reload the packs folder, add/update/remove packs with review screens, see every problem in a broken pack with line numbers, and keep trackers usable when their pack goes missing.

**Architecture:** Rust owns everything about packs: a new validator (`validate.rs`, built on `marked-yaml` for source positions), a step-level diff (`diff.rs`), a pack registry of loaded and failed files behind a lock (`registry.rs`), and two-step preview/apply operations with a folder fingerprint (`ops.rs`). Thin Tauri commands live in a new `pack_commands.rs`. The Svelte side renders results: a `/packs` route, dialogs for each screen, and a small `packFlow` state module that drives preview → dialog → apply.

**Tech Stack:** Tauri 2, Rust (serde, `marked-yaml` 0.8 with `serde-path`, sqlx/sqlite, `trash` 5, `tauri-plugin-dialog` 2, `tauri-plugin-opener` 2), SvelteKit 2 + Svelte 5 runes, vitest + @testing-library/svelte, `cargo test`.

**Spec:** `docs/superpowers/specs/2026-12-12-pack-management-design.md` (read it alongside this plan; section numbers below refer to it). Visual reference: the claude.ai artifact "Hermes pack management" (six screens), styled with the existing `--hm-*` tokens in `src/app.css`.

## Global Constraints

- The packs folder (`AppState.packs_dir`) is the single source of truth for installed packs.
- Engine stays pack-agnostic: the frontend never interprets pack structure; it renders shapes Rust sends.
- No action loses tracker progress unless the user explicitly chose "Delete the N trackers too" or "Delete tracker".
- Progress rows are never rewritten by reload/update; values above a step's new max are capped **on display only**.
- `name` and `game` are required pack fields; unknown fields are errors on every structural type except variants (free-form beyond `id`).
- Every validation problem carries `line`, `column` (1-based) and `path` (e.g. `stages[5].requires`). `line == 0` means "no location" (used only for non-file problems such as a wrong extension).
- A broken pack is treated as missing; nothing is kept in memory from before.
- Reload is all or nothing: one Apply/Cancel for the whole folder.
- Any same-id file is an update regardless of version; a same-or-lower version is noted, never blocked.
- Add never overwrites or removes a Failed file; only a Loaded file with the same id is replaced.
- Removed files go to the system trash; permanent deletion only after the user confirms, when trashing fails.
- No "keep previous version", no folder watcher, no "last opened".

**Decided while planning (not in the spec):**
- Shape errors (wrong type, missing/unknown field, unknown enum value) come from serde, which stops at the first one. A file therefore reports **one shape error, or all rule errors** (§2's checks). Rule checks only run on a file that deserialized. Reason: collecting several shape errors would mean hand-walking the whole YAML tree, a large cost for little gain while an author fixes one typo at a time.
- Rule problems get their line by looking up their path in the parsed `marked_yaml::Node` tree, so `Pack` keeps plain `String` fields and `view.rs` is untouched apart from the cap.
- Folder fingerprints hash file bytes with `std::collections::hash_map::DefaultHasher`. It is stable within one run, which is all a preview → apply needs.

## Review Focus

1. **A pack saved with a UTF-8 BOM or CRLF line endings** (common from Windows editors). It must load, and line numbers must match the editor. Test in Task 1.
2. **An empty or whitespace-only `.yaml` file.** It must become one problem, "The file is empty", not a panic or a confusing YAML error. Test in Task 1.
3. **A file in the packs folder that isn't UTF-8 or can't be read.** It must show up as a Failed card and must not stop the other packs loading. Test in Task 5.
4. **A tracker whose variants were all removed from its pack** (total 0 steps). `percentDone` must be `0`, not NaN or a panic. Test in Task 6.
5. **Starting a second preview while one is pending**, for example pressing Add while a reload dialog is open. The first token must become stale; applying it must do nothing and return `"stale"`. Test in Task 7.

---

### Task 1: Pack format and position-aware parser

**Files:**
- Modify: `src-tauri/Cargo.toml` (add `marked-yaml = { version = "0.8", features = ["serde-path"] }`; remove `serde_yaml`)
- Modify: `src-tauri/src/pack.rs` (types; remove `load_packs`, `list_pack_files`, `load_pack_from_file`; keep `resolve_template`)
- Create: `src-tauri/src/validate.rs`
- Modify: `src-tauri/src/lib.rs` (`mod validate;`; temporarily call the new loader, see Step 6)
- Modify: `packs/ffxiv-zodiac.yaml` (add `name: Zodiac Weapons` and `game: Final Fantasy XIV` after `version: 1`)

**Interfaces:**
- Produces:
  - `pack::Pack` gains `pub name: String`, `pub game: String`, `pub source: Option<String>`. All pack types derive `PartialEq` (needed by Task 4) and get `#[serde(deny_unknown_fields)]`, **except `Variant`** (it uses `#[serde(flatten)]` attrs).
  - `validate::Problem { message: String, hint: Option<String>, line: usize, column: usize, path: String }`: `#[derive(Debug, Clone, PartialEq, Serialize)]`, `#[serde(rename_all = "camelCase")]`.
  - `validate::parse_pack(text: &str) -> Result<Pack, Vec<Problem>>`
  - `validate::declared_pack_id(text: &str) -> Option<String>`: best-effort top-level `pack:` scalar, used for Failed files.

- [ ] **Step 1: Write failing tests in `validate.rs`** (module `tests`; fixture path `PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../packs/ffxiv-zodiac.yaml")`)

```rust
#[test] fn parses_the_zodiac_pack() {
    let pack = parse_pack(&zodiac_text()).expect("zodiac parses");
    assert_eq!(pack.name, "Zodiac Weapons");
    assert_eq!(pack.game, "Final Fantasy XIV");
    assert_eq!(pack.variants.len(), 10);
    assert_eq!(pack.stages.len(), 8);
}
#[test] fn unknown_field_names_line_path_and_known_fields() {
    let text = zodiac_text().replacen("  requires: relic", "  requirs: relic", 1);
    let problems = parse_pack(&text).unwrap_err();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].message, r#"Unknown field "requirs""#);
    assert_eq!(problems[0].path, "stages[1].requirs");
    assert_eq!(problems[0].line, line_of(&text, "  requirs: relic"));
    assert!(problems[0].hint.as_deref().unwrap().contains("requires"));
}
#[test] fn unknown_slot_rule_explains_itself() {
    let p = &parse_pack(&minimal().replace("one_variant_per_stage", "per_character")).unwrap_err()[0];
    assert_eq!(p.message, r#"Unknown slot rule "per_character""#);
    assert_eq!(p.hint.as_deref(), Some("This version of Hermes only knows one_variant_per_stage. The pack may need a newer Hermes."));
    assert_eq!((p.line, p.path.as_str()), (5, "slot_rule"));
}
#[test] fn missing_name_is_reported() {
    let p = &parse_pack(&minimal().replace("name: Mini\n", "")).unwrap_err()[0];
    assert_eq!(p.message, r#"Missing field "name""#);
}
#[test] fn yaml_syntax_error_has_line_and_column() {
    let p = &parse_pack("pack: x\nnot: [a pack\n").unwrap_err()[0];
    assert_eq!(p.message, "The file isn't valid YAML");
    assert!(p.line >= 2);
    assert!(p.hint.is_some());
}
#[test] fn duplicate_key_points_at_second_key() {
    let p = &parse_pack(&format!("{}name: Again\n", minimal())).unwrap_err()[0];
    assert_eq!(p.message, r#""name" appears twice"#);
    assert_eq!(p.line, minimal().lines().count() + 1);
}
#[test] fn empty_file_is_one_clear_problem() {
    for text in ["", "  \n\n"] {
        let problems = parse_pack(text).unwrap_err();
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].message, "The file is empty");
        assert_eq!((problems[0].line, problems[0].column), (1, 1));
    }
}
#[test] fn bom_and_crlf_keep_line_numbers() {
    let text = format!("\u{feff}{}", minimal().replace('\n', "\r\n").replace("one_variant_per_stage", "nope"));
    let p = &parse_pack(&text).unwrap_err()[0];
    assert_eq!(p.line, 5);
    assert!(parse_pack(&format!("\u{feff}{}", minimal().replace('\n', "\r\n"))).is_ok());
}
#[test] fn declared_id_survives_rule_breakage() {
    assert_eq!(declared_pack_id(&minimal().replace("version: 1", "version: one")), Some("mini".into()));
    assert_eq!(declared_pack_id("not: [yaml"), None);
}
```

`minimal()` returns this exact text (line 5 is `slot_rule`):

```yaml
pack: mini
version: 1
name: Mini
game: Test Game
slot_rule: one_variant_per_stage
variants:
- id: A
stages:
- id: s1
  name: Stage one
  objectives:
  - id: o1
    type: check
    name: Do it
```

`line_of(text, needle)` returns the 1-based line containing `needle`.

- [ ] **Step 2: Run them and confirm they fail**

Run: `cd src-tauri && cargo test validate::`
Expected: compile errors (`parse_pack` not found).

- [ ] **Step 3: Update `pack.rs` types and the zodiac pack**

Add the fields, derives and serde attributes listed under Interfaces. Delete the loader functions and their tests (`load_packs_*`, and `parses_the_zodiac_pack_fixture` / `parses_item_source_note_and_cost` / `unknown_slot_rule_fails_to_parse`). Move the assertions of the two fixture tests into `validate.rs` tests, calling `parse_pack`. Keep the template tests.

- [ ] **Step 4: Implement `parse_pack` and `declared_pack_id` in `validate.rs`**

- Strip a leading `\u{feff}`. Trimmed-empty text gives `The file is empty` at 1:1.
- Parse with `marked_yaml::parse_yaml_with_options(0, text, LoaderOptions::default().error_on_duplicate_keys(true))`. CRLF is handled by the scanner; the test proves it.
- Map `LoadError`s:
  - `ScanError(marker, e)` → message `The file isn't valid YAML`, hint = `e`'s description with any leading `"L:C: "` removed, line and column from `marker`.
  - `DuplicateKey(inner)` → `"<key>" appears twice` at `inner.key`'s span.
  - `TopLevelMustBeMapping` → `A pack file must start with fields like "pack:" and "version:"`.
  - Anything else → message `The file isn't valid YAML`, hint = its `Display`.
- Deserialize with `marked_yaml::from_node::<Pack>(&node)`. Map the `FromNodeError` (path from `.path()`, line and column from `.start_mark()`):
  - `UnknownFieldError(name, expected, _)` → message `Unknown field "<name>"`, hint `Expected one of: <expected joined with ", ">.`
  - An `Other` message starting `unknown variant` at a path ending in `slot_rule` → the slot-rule message and hint from the test.
  - The same at a path ending in `.type` → message `Unknown step type "<v>"`, hint `Known types: check, counter, gauge.`
  - Any other `unknown variant` → message `Unknown value "<v>"`.
  - `missing field \`x\`` → `Missing field "x"`.
  - Anything else → the error's own text without the path prefix.
- Paths use the error's own path. When it is `None`, use `""`.
- `declared_pack_id`: `parse_yaml(0, stripped)` → top-level mapping → `get_scalar("pack")` → `as_str()`.

- [ ] **Step 5: Run the tests and confirm they pass**

Run: `cd src-tauri && cargo test validate:: pack::`
Expected: all pass.

- [ ] **Step 6: Keep the app compiling**

In `lib.rs`, replace `pack::load_packs(&packs_dir)` with a local loop over `*.yaml`/`*.yml` in the folder that keeps the `Ok`s of `validate::parse_pack` and logs errors. Task 5 replaces this loop. Then run `cargo build` and confirm it succeeds.

- [ ] **Step 7: Commit**

```bash
git add src-tauri packs/ffxiv-zodiac.yaml
git commit -m "feat: position-aware pack parser with name and game fields"
```

---

### Task 2: Rule checks with line numbers

**Files:**
- Modify: `src-tauri/src/validate.rs`

**Interfaces:**
- Consumes: `parse_pack`, `Problem` (Task 1)
- Produces: `parse_pack` now also returns rule problems (all of them, in file order). Internal helper `fn locate(node: &marked_yaml::Node, path: &str) -> (usize, usize)`: walks `a.b[3].c`. If a segment is missing, it returns the deepest existing node's start.

- [ ] **Step 1: Write failing tests.** Each one builds on `minimal()` with a small edit and asserts the exact message, path and line:

| Test | Edit | message | path |
|---|---|---|---|
| `requires_unknown_stage` | stage `s1` gets `requires: s9` | `Stage "s1" requires "s9", which doesn't exist` | `stages[0].requires` |
| `requires_later_stage` | add stage `s2`; `s1` requires `s2` | `Stage "s1" requires "s2", which comes after it` (hint `A stage can only require a stage listed before it.`) | `stages[0].requires` |
| `duplicate_stage_id` | second stage with `id: s1` | `Two stages have the id "s1"` | `stages[1].id` |
| `duplicate_variant_id` | second `- id: A` | `Two variants have the id "A"` | `variants[1].id` |
| `duplicate_step_id_in_stage` | second objective `o1` | `Two steps in stage "s1" have the id "o1"` | `stages[0].objectives[1].id` |
| `duplicate_step_id_in_group` | group `g` with two `o2` | `Two steps in group "g" of stage "s1" have the id "o2"` | `stages[0].groups[0].objectives[1].id` |
| `duplicate_group_and_item_ids` | two groups `g`; two items `i` | `Two groups in stage "s1" have the id "g"` / `Two items have the id "i"` | `…groups[1].id` / `items[1].id` |
| `counter_without_target` | `type: counter`, no target | `Step "o1" needs a target` (hint `Counter and gauge steps need a target: how many to reach.`) | `stages[0].objectives[0]` |
| `cost_unknown_item` | objective cost `item: nope, qty: 1` | `Cost refers to item "nope", which isn't in items` | `stages[0].objectives[0].costs[0].item` |
| `cost_item_and_currency` | cost with both | `A cost needs either an item or a currency, not both` | `…costs[0]` |
| `cost_neither` | cost `qty: 1` only | `A cost needs an item or a currency` | `…costs[0]` |
| `unknown_duty` | `duty: d9` | `Step "o1" refers to duty "d9", which isn't in duties` | `stages[0].objectives[0].duty` |
| `no_variants_or_stages` | `variants: []`, `stages: []` | `A pack needs at least one variant` / `A pack needs at least one stage` | `variants` / `stages` |

Plus `reports_every_rule_problem`: one file containing three of the problems above returns three problems, sorted by line. Plus `zodiac_has_no_rule_problems`.

- [ ] **Step 2: Run them and confirm they fail.** `cargo test validate::`. Expected: the new tests fail because `parse_pack` returns `Ok`.

- [ ] **Step 3: Implement `fn check_rules(pack: &Pack, node: &Node) -> Vec<Problem>`** and call it from `parse_pack` after deserializing. Return `Err` if the list is non-empty. Costs are checked at all three levels (stage, group, objective).

- [ ] **Step 4: Run the tests and confirm they pass.** `cargo test validate::`

- [ ] **Step 5: Commit** `feat: pack rule checks with line numbers`

---

### Task 3: Display cap and overall progress

**Files:**
- Modify: `src-tauri/src/view.rs`

**Interfaces:**
- Produces: `view::overall_progress(view: &TrackerView) -> Fraction` (sum of every `per_variant.progress`, the same as `AppHeader.svelte`'s `overallProgress`).

- [ ] **Step 1: Write failing tests**
  - `stored_value_above_target_is_capped`: a counter with target 2 and stored progress 5 → `value == 2`, objective complete.
  - `check_value_is_capped_at_one`: stored 3 on a check → `value == 1`.
  - `overall_progress_sums_all_cells`: assert done and total on an existing test pack.

- [ ] **Step 2: Run them and confirm they fail.** `cargo test view::`

- [ ] **Step 3: Implement the cap in `build_objective_view`:** `value = min(stored, max)`, where max = `1` for `Check`, otherwise `target.unwrap_or(0)`. Then add `overall_progress`.

- [ ] **Step 4: Run the tests and confirm they pass.** `cargo test view::`

- [ ] **Step 5: Commit** `feat: cap displayed progress at current target`

---

### Task 4: Pack diff

**Files:**
- Create: `src-tauri/src/diff.rs` (`mod diff;` in `lib.rs`)

**Interfaces:**
- Produces (all `#[derive(Debug, Clone, PartialEq, Serialize)]`, `#[serde(rename_all = "camelCase")]`):

```rust
pub struct StepRef { pub stage: String, pub group: Option<String>, pub step: String } // display names (stage name, group name, step name template)
pub struct StepChange { pub before: StepRef, pub after: StepRef, pub target_before: Option<u32>, pub target_after: Option<u32> } // targets are effective max (check = 1)
pub struct PackDiff {
    pub steps_added: Vec<StepRef>, pub steps_changed: Vec<StepChange>, pub steps_removed: Vec<StepRef>,
    pub stages_added: Vec<String>, pub stages_removed: Vec<String>,      // stage names
    pub variants_added: Vec<String>, pub variants_removed: Vec<String>,  // variant ids
    pub locking_changed: Vec<String>,                                    // names of stages whose `requires` or `ordered` changed
    pub cosmetic_changed: bool,
}
impl PackDiff { pub fn affects_progress(&self) -> bool; pub fn is_empty(&self) -> bool }
pub fn diff_packs(old: &Pack, new: &Pack) -> PackDiff
```

Rules (spec §4):
- A step's key is `(stage id, group id or "", objective id)`.
- Changed means: same key, and a different name template, effective max, or kind.
- Steps of added or removed stages also appear in `steps_added` / `steps_removed`.
- `affects_progress` = any list non-empty.
- `cosmetic_changed` = `!affects_progress() && old != new`.
- `is_empty` = `!affects_progress() && !cosmetic_changed`.

- [ ] **Step 1: Write failing tests**
  - `identical_packs_are_empty`
  - `added_removed_renamed_retargeted_steps`: one of each; assert the lists and `affects_progress`
  - `type_change_same_id_is_changed`: check → counter target 3
  - `moving_a_step_into_a_group_is_removed_plus_added`
  - `requires_or_ordered_change_is_locking_change`
  - `note_or_cost_edit_is_cosmetic_only`: `affects_progress() == false`, `cosmetic_changed == true`
  - `variant_removed_and_stage_added`

- [ ] **Step 2: Run them and confirm they fail.** `cargo test diff::`

- [ ] **Step 3: Implement `diff_packs`.** Output order follows the new pack's order for added and changed steps, and the old pack's order for removed ones.

- [ ] **Step 4: Run the tests and confirm they pass.** `cargo test diff::`

- [ ] **Step 5: Commit** `feat: step-level pack diff`

---

### Task 5: Pack registry and AppState

**Files:**
- Create: `src-tauri/src/registry.rs` (`mod registry;`)
- Modify: `src-tauri/src/lib.rs` (AppState, startup)
- Modify: `src-tauri/src/commands.rs` (read packs through the registry; `PackSummary` gets real name, game, version)
- Modify: `src/lib/types.ts` (`PackSummary`: add `game: string; version: number`)

**Interfaces:**
- Produces:

```rust
pub struct LoadedPack { pub file_name: String, pub size: u64, pub pack: Arc<Pack> }
pub struct FailedFile { pub file_name: String, pub problems: Vec<Problem>, pub declared_id: Option<String> }
pub enum PackEntry { Loaded(LoadedPack), Failed(FailedFile) }          // all Clone
#[derive(Clone, Default)] pub struct PackRegistry { pub entries: Vec<PackEntry> } // sorted by file name
impl PackRegistry {
    pub fn scan(dir: &Path) -> PackRegistry;
    pub fn pack(&self, id: &str) -> Option<Arc<Pack>>;
    pub fn loaded(&self) -> impl Iterator<Item = &LoadedPack>;
    pub fn failed(&self) -> impl Iterator<Item = &FailedFile>;
    pub fn remove_file(&mut self, file_name: &str);
}
pub type Fingerprint = BTreeMap<String, u64>;      // file name → content hash, .yaml/.yml only
pub fn fingerprint(dir: &Path) -> Fingerprint;
pub fn hash_bytes(bytes: &[u8]) -> u64;
pub struct InstallTarget { pub file_name: String, pub replaces: Option<String> }  // Clone, Debug, PartialEq
pub fn install_target(reg: &PackRegistry, pack_id: &str) -> InstallTarget;

// lib.rs
pub struct AppState {
    pub pool: SqlitePool,
    pub packs: std::sync::RwLock<registry::PackRegistry>,
    pub pending: std::sync::Mutex<Option<ops::Pending>>,  // add this field in Task 7
    pub packs_dir: PathBuf,
}
```

- `commands::find_pack(state, id) -> Result<Arc<Pack>, String>` clones the `Arc` and releases the lock **before any `.await`**. Never hold the guard across an await.
- Missing-pack error text stays `pack not found: <id>`.

Scan rules (spec §3, plan Global Constraints):
- Bytes that can't be read or aren't UTF-8 → Failed, with one problem `Hermes couldn't read this file` (hint: the IO or UTF-8 error), at 1:1.
- Duplicate ids: the second Loaded-able file (by file name) becomes Failed: message `Another file, <first>, already provides the pack "<id>"`, at the `pack:` line, path `pack`.
- Failed files never claim an id.

`install_target` rules (spec §7):
- `replaces` = the Loaded file with that id.
- `file_name` = `<id>.yaml` when it is free or is the replaced file. Otherwise the first free `<id>-2.yaml`, `<id>-3.yaml`, …, where "free" means no entry of any status has that name.

- [ ] **Step 1: Write failing tests** (temp dirs as in the old `load_packs` test)
  - `scan_loads_valid_and_lists_failures_with_problems`: zodiac + `broken.yaml` + `readme.txt` → 1 loaded, 1 failed with a line ≥ 1, txt ignored
  - `duplicate_id_second_file_fails_and_names_first`
  - `unreadable_or_non_utf8_file_is_a_failed_entry`: write bytes `[0xff, 0xfe, 0x00]`; the other packs still load
  - `failed_file_does_not_shadow_valid_pack`: `a.yaml` broken but declaring `ffxiv-zodiac`, and `b.yaml` valid → `b` is Loaded
  - `fingerprint_changes_when_a_file_changes_or_appears`
  - `install_target_cases`: new id → `x.yaml`; same id loaded as `x.yaml` → `x.yaml` replaces `x.yaml`; loaded as `wip.yaml` → `x.yaml` replaces `wip.yaml`; `x.yaml` is a Failed file → `x-2.yaml`, replaces `None`; `x.yaml` and `x-2.yaml` both taken → `x-3.yaml`

- [ ] **Step 2: Run them and confirm they fail.** `cargo test registry::`

- [ ] **Step 3: Implement `registry.rs`.** Switch `AppState` (without `pending` yet), startup (`PackRegistry::scan`, replacing Task 1's temporary loop) and all existing commands to the registry.

- [ ] **Step 4: Run the tests and confirm they pass.** `cargo test` (the whole crate) and `bun run check`.

- [ ] **Step 5: Commit** `feat: pack registry with failed files`

---

### Task 6: Tracker data for the list and for deletion

**Files:**
- Modify: `src-tauri/src/db.rs`, `src-tauri/src/commands.rs` (`list_trackers`, new `delete_tracker`), `src-tauri/src/lib.rs` (register), `src/lib/types.ts`, `src/lib/api.ts`

**Interfaces:**
- Produces:
  - `db::delete_tracker(pool, tracker_id: &str) -> Result<(), sqlx::Error>`: deletes `objective_progress`, `tracker_variants` and `trackers` rows in one transaction.
  - `db::delete_trackers_for_pack(pool, pack_id: &str) -> Result<usize, sqlx::Error>`: the same, for every tracker of the pack.
  - `db::tracker_counts_by_pack(pool) -> Result<HashMap<String, usize>, sqlx::Error>`
  - `TrackerSummary` gains `variant_count: usize`, `percent_done: Option<u32>` (`None` when the pack is missing) and `pack_missing: bool`.
    - `percent_done` = `round(done * 100 / total)` from `view::overall_progress`, and `0` when `total == 0`.
    - `variant_count` counts only variants that still exist in the pack, or all rows when the pack is missing.
  - Tauri command `delete_tracker(tracker_id: String) -> Result<(), String>`.
  - TS: `TrackerSummary` gains `variantCount: number; percentDone: number | null; packMissing: boolean`, and `api.deleteTracker(trackerId: string): Promise<void>`.

- [ ] **Step 1: Write failing db tests**
  - `delete_tracker_removes_all_its_rows`: other trackers are untouched
  - `delete_trackers_for_pack_only_touches_that_pack`: returns the count
  - `tracker_counts_by_pack_groups`

- [ ] **Step 2: Write a failing test for the summary builder.** Extract `fn summarize(row: TrackerRow, pack: Option<&Pack>, variant_ids: &[String], progress: &ProgressMap) -> TrackerSummary` in `commands.rs` and test:
  - `summary_percent_rounds`: 1 of 3 → 33
  - `summary_missing_pack`: `percent_done == None`, `pack_missing == true`
  - `summary_zero_total_is_zero_percent`: the tracker's only variant was removed from the pack → `Some(0)`, `variant_count == 0`

- [ ] **Step 3: Run them and confirm they fail.** `cargo test db:: commands::`

- [ ] **Step 4: Implement them, register `delete_tracker`, and update `types.ts` and `api.ts`.**

- [ ] **Step 5: Run the tests and confirm they pass.** `cargo test`, `bun run check`, `bun run test`

- [ ] **Step 6: Commit** `feat: tracker progress summary and deletion`

---

### Task 7: Reload with preview and apply

**Files:**
- Create: `src-tauri/src/ops.rs` (`mod ops;`)
- Create: `src-tauri/src/pack_commands.rs` (`mod pack_commands;`)
- Modify: `src-tauri/src/lib.rs` (add `AppState.pending`, register commands)

**Interfaces:**
- Consumes: `PackRegistry`, `fingerprint`, `diff_packs`, `db::tracker_counts_by_pack`
- Produces:

```rust
#[serde(rename_all = "camelCase")] pub enum ChangeKind { New, Back, Changed, Gone, Broken, Failed }
#[serde(rename_all = "camelCase")] pub struct PackChange {
    pub pack_id: Option<String>, pub name: String /* pack name, or file name for Failed */, pub file_name: String,
    pub kind: ChangeKind, pub tracker_count: usize, pub diff: Option<PackDiff>, pub needs_confirm: bool,
}
pub fn compare_registries(current: &PackRegistry, next: &PackRegistry, tracker_counts: &HashMap<String, usize>) -> Vec<PackChange>;

pub struct Pending { pub token: String, pub folder: Fingerprint, pub action: PendingAction }
pub enum PendingAction { Reload { next: PackRegistry }, Install { source: PathBuf, source_hash: u64, target: InstallTarget } } // Install used in Task 8
#[derive(Debug, PartialEq)] pub enum ApplyError { Stale, Io(String) }
pub fn apply_pending(pending: Pending, dir: &Path) -> Result<PackRegistry, ApplyError>; // Reload: Stale if fingerprint(dir) != pending.folder, else Ok(next)

// pack_commands.rs; JSON uses #[serde(tag = "status", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ReloadOutcome { Applied { changes: Vec<PackChange> }, NeedsConfirm { token: String, changes: Vec<PackChange> } }
#[tauri::command] reload_packs() -> Result<ReloadOutcome, String>
#[tauri::command] apply_pending(token: String) -> Result<(), String>   // Err("stale") for unknown/old token or changed folder; pending is cleared either way
#[tauri::command] cancel_pending()
```

`compare_registries` rules (spec §4, §6):
- **Loaded id in both:** diff them. If the diff is empty, report nothing. Otherwise `Changed`, with `needs_confirm = trackers > 0 && diff.affects_progress()`.
- **Loaded only in next:** `Back` if trackers > 0, else `New`. Never needs confirmation.
- **Loaded only in current:** `Broken` if a next Failed entry has the same file name or `declared_id == id`, else `Gone`. `needs_confirm = trackers > 0`.
- **A next Failed file** that isn't identical (file name and problems) to a current Failed file, and isn't already reported as `Broken`: `Failed`, never needs confirmation.

`reload_packs`:
1. Scan, then compare with the current registry.
2. If no change needs confirmation, swap the registry and return `Applied`.
3. Otherwise store a `Pending` (new uuid token, current fingerprint), replacing any earlier one, and return `NeedsConfirm` with **all** changes.

- [ ] **Step 1: Write failing `ops` tests** (temp dirs, registries built with `scan`)
  - `cosmetic_edit_on_tracked_pack_needs_no_confirm`
  - `removing_a_step_on_tracked_pack_needs_confirm`
  - `same_edit_on_untracked_pack_needs_no_confirm`
  - `pack_becoming_broken_is_broken_and_needs_confirm_when_tracked`
  - `deleted_file_is_gone`
  - `returning_id_with_trackers_is_back`
  - `unchanged_failed_file_is_not_reported`
  - `apply_reload_is_stale_after_folder_edit`: edit a file after building the `Pending` → `Err(ApplyError::Stale)`
  - `apply_reload_returns_next_registry_when_unchanged`

- [ ] **Step 2: Write a failing test for the pending slot.** Extract `fn take_pending(slot: &Mutex<Option<Pending>>, token: &str) -> Option<Pending>` (returns it only when the token matches; always clears) and test `second_preview_makes_first_token_stale`: store A, replace it with B, `take_pending(A)` → `None`, and the slot is now empty.

- [ ] **Step 3: Run them and confirm they fail.** `cargo test ops:: pack_commands::`

- [ ] **Step 4: Implement `ops.rs`, the three commands and the `AppState.pending` field, and register them.**

- [ ] **Step 5: Run the tests and confirm they pass.** `cargo test`

- [ ] **Step 6: Commit** `feat: reload packs with preview and apply`

---

### Task 8: Add pack (preview, install)

**Files:**
- Modify: `src-tauri/src/ops.rs`, `src-tauri/src/pack_commands.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Produces:

```rust
#[serde(rename_all = "camelCase")] pub struct PackDetails { pub id: String, pub name: String, pub game: String, pub version: u32, pub stage_names: Vec<String>, pub variant_ids: Vec<String> }
#[serde(rename_all = "camelCase")] pub struct FileInfo { pub file_name: String, pub size_bytes: u64, pub folder: String } // folder: source's parent, with $HOME shown as "~"
// #[serde(tag = "status", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AddPreview {
    Invalid { file_name: String, problems: Vec<Problem> },
    New { token: String, file: FileInfo, pack: PackDetails, trackers_waiting: usize, lookalike: Option<String> },
    Update { token: String, file: FileInfo, installed: PackDetails, incoming: PackDetails, diff: PackDiff,
             tracker_count: usize, version_not_newer: bool, lookalike: Option<String> },
    InFolder,
}
pub fn preview_add(reg: &PackRegistry, dir: &Path, source: &Path, tracker_counts: &HashMap<String, usize>) -> (AddPreview, Option<Pending>);
#[tauri::command] preview_add(path: String) -> Result<AddPreview, String>
```

Rules:
- `InFolder`: the source's canonical parent is the canonical packs dir. The frontend then calls `reload_packs`.
- The extension must be `.yaml` or `.yml`. Otherwise `Invalid`, with one problem `Only .yaml or .yml files can be added`, line 0.
- `lookalike`: the file name of a Failed entry whose `declared_id` equals the incoming id.
- `trackers_waiting`: the tracker count for an id that isn't loaded.
- `version_not_newer`: `incoming.version <= installed.version`.
- `Pending::Install` records the source hash, the folder fingerprint and `install_target(reg, id)`.

`apply_pending` for `Install`:
1. Return `Stale` if the folder fingerprint or the source hash changed.
2. Write the source bytes to `<dir>/<target>.tmp`, then rename to `<target>`.
3. If `replaces` is `Some(f)` and `f != target`, remove `f`.
4. Return `PackRegistry::scan(dir)`.

- [ ] **Step 1: Write failing tests**
  - `invalid_file_returns_every_problem_and_no_pending`
  - `wrong_extension_is_invalid_line_zero`
  - `new_id_is_new_with_details`: zodiac → 8 stage names, 10 variant ids
  - `same_id_is_update_with_diff_and_version_not_newer`
  - `lookalike_failed_file_is_named`
  - `file_inside_packs_dir_is_in_folder`
  - `install_copies_and_never_touches_source_or_failed_files`
  - `update_from_differently_named_file_removes_old_loaded_file`
  - `install_is_stale_if_source_changed`

- [ ] **Step 2: Run them and confirm they fail.** `cargo test ops::`

- [ ] **Step 3: Implement the preview, the install apply and the command, and register them.**

- [ ] **Step 4: Run the tests and confirm they pass.** `cargo test`

- [ ] **Step 5: Commit** `feat: add and update packs from a file`

---

### Task 9: Remove, trash, folder actions and plugins

**Files:**
- Modify: `src-tauri/Cargo.toml` (`trash = "5"`, `tauri-plugin-dialog = "2"`), `src-tauri/src/lib.rs` (`.plugin(tauri_plugin_dialog::init())`, register commands), `src-tauri/capabilities/default.json` (add `"dialog:allow-open"`), `package.json` (`@tauri-apps/plugin-dialog`: `"^2"`), `src-tauri/src/ops.rs`, `src-tauri/src/pack_commands.rs`

**Interfaces:**
- Produces:

```rust
#[derive(Debug, PartialEq)] pub enum RemoveFileError { TrashUnavailable, Io(String) }
pub fn remove_file(path: &Path, permanent: bool) -> Result<(), RemoveFileError>; // permanent=false → trash::delete; on its error → TrashUnavailable
#[tauri::command] remove_pack(pack_id: String, delete_trackers: bool, permanent: bool) -> Result<(), String>  // Err("trash_unavailable") → UI asks, retries with permanent=true
#[tauri::command] remove_failed_file(file_name: String, permanent: bool) -> Result<(), String>
#[tauri::command] reveal_pack_file(file_name: String) -> Result<(), String>  // tauri_plugin_opener::OpenerExt::reveal_item_in_dir
#[tauri::command] open_packs_dir() -> Result<(), String>                     // OpenerExt::open_path(dir, None::<&str>)
#[tauri::command] list_pack_entries() -> Result<PackLibrary, String>
// #[serde(tag = "status", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PackEntryView {
    Loaded { file_name: String, id: String, name: String, game: String, version: u32, variant_count: usize, stage_count: usize, tracker_count: usize },
    Failed { file_name: String, problems: Vec<Problem>, declared_id: Option<String> },
}
#[serde(rename_all = "camelCase")] pub struct PackLibrary { pub dir: String, pub entries: Vec<PackEntryView> }
```

- `remove_pack` removes the file first, then (if `delete_trackers`) `db::delete_trackers_for_pack`, then `registry.remove_file(..)`. It does **not** rescan, so unrelated folder edits aren't applied unreviewed. It also clears any pending operation.
- File names from the frontend are checked: they must name an existing registry entry, which prevents path traversal.

- [ ] **Step 1: Write failing tests**
  - `remove_file_permanent_deletes`
  - `file_name_not_in_registry_is_rejected`: `pack_commands` helper `fn entry_path(reg, dir, file_name) -> Result<PathBuf, String>`
  - `list_view_counts_trackers`: a helper building `PackLibrary` from a registry and counts

  Trash itself isn't unit-tested (it is system-dependent); it gets a manual check in Task 12.

- [ ] **Step 2: Run them and confirm they fail.** `cargo test`

- [ ] **Step 3: Implement it, then add the plugins and capability.** `bun install`.

- [ ] **Step 4: Run the tests and confirm they pass.** `cargo test`, `cargo build`

- [ ] **Step 5: Commit** `feat: remove packs, folder actions, dialog plugin`

---

### Task 10: Frontend API, types and the pack flow

**Files:**
- Modify: `src/lib/types.ts`, `src/lib/api.ts`
- Create: `src/lib/packFlow.svelte.ts`, `src/lib/packFlow.test.ts`, `src/lib/problemsText.ts`, `src/lib/problemsText.test.ts`

**Interfaces:**
- Produces:
  - TS mirrors of every Rust type from Tasks 2–9, camelCase and discriminated by `status` / `kind`: `Problem`, `PackEntry`, `PackLibrary`, `StepRef`, `StepChange`, `PackDiff`, `ChangeKind`, `PackChange`, `ReloadOutcome`, `PackDetails`, `FileInfo`, `AddPreview`.
  - `api.ts`:
    - `listPackEntries()`, `reloadPacks()`, `previewAdd(path)`, `applyPending(token)`, `cancelPending()`
    - `removePack(packId, deleteTrackers, permanent)`, `removeFailedFile(fileName, permanent)`
    - `revealPackFile(fileName)`, `openPacksDir()`
    - `choosePackFile(): Promise<string | null>`: `open({ filters: [{ name: "Pack", extensions: ["yaml", "yml"] }] })` from `@tauri-apps/plugin-dialog`
  - `problemsAsText(fileName: string, problems: Problem[]): string`. Format: first line the file name, then one line per problem, `- line L (path): message. hint` (omit `line L (path): ` when line is 0; omit ` hint` when null).
  - `createPackFlow(onChanged: () => void)` returns:
    - getters `dialog: FlowDialog | null`, `notice: string | null`, `staleNote: boolean`
    - methods `add(path: string)`, `reload()`, `confirm()`, `cancel()`, `dismissNotice()`
    - `type FlowDialog = { kind: "error"; fileName: string; problems: Problem[] } | { kind: "review"; preview: Extract<AddPreview, {status: "new"}> } | { kind: "update"; preview: Extract<AddPreview, {status: "update"}> } | { kind: "reload"; token: string; changes: PackChange[] }`

Flow rules:
- `add`: `invalid` → error dialog; `new` / `update` → review / update dialog; `inFolder` → `reload()`.
- `reload`:
  - `applied` → `onChanged()`, then the notice `Reloaded. Nothing changed.`, or `Reloaded: <names joined ", "> changed.`
  - `needsConfirm` → reload dialog.
- `confirm`: `applyPending(token)`.
  - On success: close the dialog, call `onChanged()`, and set the notice to `Installed <name>`, `Updated <name> to v<n>` or `Reloaded.`
  - On the error `"stale"`: re-run the same `add(path)` / `reload()` with `staleNote = true`. The dialog shows `The files changed since you looked; here's the latest.`
  - Any other error becomes the notice.
- `cancel`: `cancelPending()`, close the dialog, reset `staleNote`.

- [ ] **Step 1: Write failing tests**
  - `problemsText.test.ts`: two problems, one with a hint and one with line 0 → the exact expected string.
  - `packFlow.test.ts` (`vi.mock("$lib/api")`):
    - each `add` status opens the right dialog, and `inFolder` calls `reloadPacks`
    - applied reload sets the notice and calls `onChanged`
    - confirm success closes the dialog and sets `Updated Zodiac Weapons to v2`
    - a confirm that rejects with `"stale"` re-runs `previewAdd` with the same path and sets `staleNote`
    - cancel calls `cancelPending`

- [ ] **Step 2: Run them and confirm they fail.** `bun run test`

- [ ] **Step 3: Implement it.** `bun run check`

- [ ] **Step 4: Run the tests and confirm they pass.** `bun run test`

- [ ] **Step 5: Commit** `feat: frontend pack API and flow`

---

### Task 11: Header navigation and the Packs page

**Files:**
- Modify: `src/lib/components/AppHeader.svelte`, `AppHeader.test.ts`
- Create: `src/routes/packs/+page.svelte`, `src/lib/components/PackCard.svelte`, `FailedPackCard.svelte`, `ProblemList.svelte`, `DropZone.svelte`, and tests `PackCard.test.ts`, `FailedPackCard.test.ts`

**Interfaces:**
- Consumes: Task 10's API and `createPackFlow`
- Produces:
  - `ProblemList` props `{ problems: Problem[] }`: each item shows the message, the hint (if any) and `line L · path` (hidden when line is 0). Reused by Task 12.
  - `PackCard` props `{ entry: Extract<PackEntry, {status:"loaded"}>; onRemove: () => void; onUpdate: () => void; onReveal: () => void }`
  - `FailedPackCard` props `{ entry: Extract<PackEntry, {status:"failed"}>; onReload; onReveal; onRemove }`

Page content (spec §9, design screen 1):
- **Header nav:** `Trackers` (`/`) and `Packs` (`/packs`), with `aria-current="page"` on the active one (from `$app/state` `page.url.pathname`), shown on every page.
- **Title block:** `Library · N files`, heading `Packs`, and the description `A pack describes what a tracker follows: its stages, steps and variants. Every tracker is built from one pack.`
- **Actions:** `Open packs folder`, `Reload`, `Add pack` (`choosePackFile` → `flow.add`).
- **`PackCard`:** initial letter of the name; name; `v<version>`; `Loaded`; game; `<n> variants · <n> stages`; `<id> · <fileName>`; `Used by N trackers` linking to `/` (hidden at 0); ⋯ menu with `Show file in folder` / `Update from file…` / `Remove pack…`.
- **`FailedPackCard`:**
  - file name and `Couldn't load`
  - the first problem as `Line L, column C: <message>. Fix the file and press Reload, or remove it.`
  - when there are several problems, a `Show all N problems` toggle revealing `ProblemList`
  - buttons `Reload` / `Show in folder` / `Remove file`
- **`DropZone`:**
  - `Drop a pack file here, or choose a file` and `.yaml or .yml · it's checked before anything is installed`
  - the drop is handled page-wide with `getCurrentWebview().onDragDropEvent` (type `drop`, first path → `flow.add`), unsubscribed on destroy
- **Footer:** `Packs live in <dir> · files changed there show up after Reload.`
- **Empty state:** `No packs yet. Add one to start a tracker.`
- **Notice:** `flow.notice` shown as a dismissible status line under the title (`role="status"`).
- **Query `?add=1`:** opens `choosePackFile` on mount. It is used by Task 13.
- **"Update from file…":** the same as Add (the flow decides new versus update).

- [ ] **Step 1: Write failing tests**
  - `AppHeader`: both nav links present, with `aria-current` on the right one
  - `PackCard`: shows name, `v1`, game, counts, `Used by 2 trackers`; hides "Used by" at 0
  - `FailedPackCard`: first-problem sentence with line and column; `Show all 2 problems` reveals both

- [ ] **Step 2: Run them and confirm they fail.** `bun run test`

- [ ] **Step 3: Implement the components and the page.** The remove action opens the dialog from Task 12, so leave a no-op `onRemove` until then.

- [ ] **Step 4: Run the tests and confirm they pass.** `bun run test`, `bun run check`

- [ ] **Step 5: Commit** `feat: packs page`

---

### Task 12: Dialogs (error, review, update, reload, remove)

**Files:**
- Create: `src/lib/components/AddErrorDialog.svelte`, `AddReviewDialog.svelte`, `UpdatePackDialog.svelte`, `ReloadDialog.svelte`, `ChangeSummary.svelte`, `RemovePackDialog.svelte`, with tests `AddErrorDialog.test.ts`, `ChangeSummary.test.ts`, `RemovePackDialog.test.ts`
- Modify: `src/routes/packs/+page.svelte` (render `flow.dialog`, remove flow)

**Interfaces:**
- Consumes: `FlowDialog`, `ProblemList`, `problemsAsText`, `PackDiff`, `PackChange`, `TrackerSummary`
- Produces: `ChangeSummary` props `{ diff: PackDiff }`. It is used by both `UpdatePackDialog` and `ReloadDialog`.

All dialogs use `role="dialog"` (`alertdialog` for error and remove), `aria-modal`, and are labelled by their heading. Escape = Cancel or Close. Copy (spec §7–8, design screens 2–5):

- **`ChangeSummary`:** three rows, each shown only when non-zero:
  - `+ N steps added`: `Start at 0 in every tracker`
  - `~ N steps renamed or re-targeted`: `Progress kept, capped at new target`
  - `− N steps removed`: `Progress on them is hidden, not deleted`

  Then one line per non-empty stage, variant or locking list (`Stages added: …`, `Variants removed: …`, `Unlock rules changed: …`), and a `See every change` expander listing each step as `Stage › Group › step` (with `old → new target` for changes). When only cosmetic changes exist: `Only text, notes or costs changed.`
- **`AddErrorDialog`:**
  - heading `This file isn't a pack Hermes can read`, sub-line `Nothing was installed. Fix the file and try again.`
  - the file name, then `ProblemList`
  - `Copy details` (`navigator.clipboard.writeText(problemsAsText(...))`, then the button reads `Copied`), `Close`, `Choose another file`
- **`AddReviewDialog`:**
  - kicker `Add pack`, heading `Install <name>?`
  - file row: initial, `<name> · v<version>`, `<fileName> · <size KB, 1 decimal> · from <folder>`, `Change file`
  - details list: Game / Pack id / Stages (joined `, `) / Variants (chips)
  - checks list: `The file reads as a valid Hermes pack`, `No pack with the id <id> is installed`, `Every stage it depends on exists in the pack`
  - when `trackersWaiting > 0`: `<N> trackers will use this pack again`
  - when `lookalike`: `<lookalike> in your packs folder also looks like this pack and couldn't load`
  - footnote `Hermes copies the file into your packs folder, so moving or deleting the original later is fine.`
  - `Cancel` / `Install pack`
- **`UpdatePackDialog`:**
  - kicker `Add pack · already installed`, heading `Update <name> to v<incoming>?`
  - line `This file has the same pack id as one you have, so it replaces it.` plus ` Your N trackers switch to v<incoming> and keep their progress.` when N > 0
  - when `versionNotNewer`: `This file's version (v<i>) isn't newer than the installed one (v<j>).`
  - Installed → This file comparison: version, `<n> stages · <n> variants`
  - `ChangeSummary`, the lookalike line, `Cancel` / `Update to v<incoming>`
  - no keep-a-copy checkbox
- **`ReloadDialog`:**
  - heading `Apply changes from the packs folder?`
  - one section per change with `needsConfirm`: name, kind text
    - `changed` → `ChangeSummary`
    - `gone` → `The file is gone. <N> trackers will show "pack missing".`
    - `broken` → `It no longer loads. <N> trackers will show "pack missing" until it's fixed.` plus `ProblemList`
  - then `Also in this reload:` listing the other changes in one line each (`<name>: new pack` / `back, N trackers use it again` / `updated` / `couldn't load`)
  - the stale note when set
  - `Cancel` / `Apply`
- **`RemovePackDialog`** props `{ entry; trackers: TrackerSummary[] /* filtered to this pack */; onDone: () => void }`:
  - **No trackers:** heading `Remove <name>?`, line `The file moves to your system trash.`, `Cancel` / `Remove pack`.
  - **With trackers:**
    - line `N trackers are built from this pack. Choose what happens to them.`
    - a list of `<name>` with `<variantCount> variants · <percentDone>% done`
    - radios, defaulting to keep: `Keep the trackers and their progress` (`They show as "pack missing" until you add the pack again, then pick up where you left off.`) and `Delete the N trackers too` (`Their progress is gone for good. This can't be undone.`)
    - footnote `The file moves to your system trash, so the pack itself can be restored from there.`
    - button text `Remove pack`, or `Remove pack and N trackers`
  - **On `"trash_unavailable"`:** replace the body with `Hermes couldn't move the file to the trash. Delete it permanently instead?` and `Cancel` / `Delete permanently` (retries with `permanent: true`).
- **Remove file (Failed card):** the same component without trackers, heading `Remove <fileName>?`, calling `removeFailedFile`.

- [ ] **Step 1: Write failing tests**
  - `ChangeSummary`: counts and consequence lines, hidden rows at zero, the cosmetic-only text, the expander lists step names
  - `AddErrorDialog`: lists every problem with `line 4 · slot_rule`; Copy details writes the `problemsAsText` output (mock the clipboard)
  - `RemovePackDialog`: the default button reads `Remove pack`; choosing delete → `Remove pack and 2 trackers`, and confirm calls `removePack("ffxiv-zodiac", true, false)`; a `"trash_unavailable"` rejection shows the permanent prompt, and confirming calls `removePack(…, true)`

- [ ] **Step 2: Run them and confirm they fail.** `bun run test`

- [ ] **Step 3: Implement the dialogs and wire them into the Packs page.**

- [ ] **Step 4: Run the tests and confirm they pass.** `bun run test`, `bun run check`

- [ ] **Step 5: Manual check** (`bun run tauri dev`):
  - Add the repo's zodiac pack from `~/Downloads` (review screen), then the same file again with one step removed (update screen)
  - Break a file in the folder and press Reload (reload dialog with the broken section)
  - Remove a pack with trackers kept, and check the file is in the system trash

- [ ] **Step 6: Commit** `feat: pack dialogs`

---

### Task 13: Trackers page with missing packs

**Files:**
- Create: `src/lib/missingPacks.ts`, `src/lib/missingPacks.test.ts`, `src/lib/components/MissingPackBanner.svelte`
- Modify: `src/routes/+page.svelte`, `src/lib/components/NewTrackerDialog.svelte`, `src/routes/tracker/[id]/+page.svelte`

**Interfaces:**
- Consumes: `TrackerSummary` (Task 6), `PackEntry` (Task 10), `deleteTracker`
- Produces:
  - `missingPackBanners(trackers: TrackerSummary[], entries: PackEntry[]): MissingBanner[]`
  - `type MissingBanner = { packId: string; trackerIds: string[]; action: { kind: "add" } | { kind: "seePacks"; fileName: string | null } }`. A Failed entry with `declaredId === packId` → `seePacks` with that file name. Otherwise, any Failed entry with `declaredId === null` → `seePacks` with `null`. Otherwise `add`.

Page content (spec §10, design screen 6):
- **Banner:** `N trackers need the pack <id>` and `Their progress is saved. Add the pack again (any version with the same id) and they open as before.`
  - action `Add pack` → `goto("/packs?add=1")`
  - for `seePacks`, the text becomes `<id> couldn't load (<fileName>)` (or `A pack file couldn't load` when `fileName` is null), with action `See Packs` → `/packs`
- **Rows:** name and `<variantCount> variants · <percentDone>% done`. Missing-pack rows add the pack id, a `Pack missing` badge and `Delete tracker` (confirm `Delete <name>? Its progress is gone for good.`). Clicking a missing row runs its banner's action.
- **`New tracker`:** disabled when `listPacks()` is empty. The `NewTrackerDialog` empty text becomes `No packs yet. Add one on the Packs page.`, with a link to `/packs`.
- **Tracker route:** if the tracker's summary has `packMissing`, render `This tracker's pack (<packId>) is missing. Its progress is saved.` and a `Go to Packs` link instead of the grid.

- [ ] **Step 1: Write failing tests**
  - `missingPacks.test.ts`: groups by pack id; `seePacks` with a matching declared id; `seePacks` null when an unreadable failed file exists; otherwise `add`; no banners when nothing is missing

- [ ] **Step 2: Run them and confirm they fail.** `bun run test`

- [ ] **Step 3: Implement it.**

- [ ] **Step 4: Run the tests and confirm they pass.** `bun run test`, `bun run check`, `cd src-tauri && cargo test`

- [ ] **Step 5: Manual check:**
  - Remove the zodiac pack, keeping its trackers → banner and rows appear
  - Add it back → the trackers open with their progress

- [ ] **Step 6: Commit** `feat: trackers with a missing pack`
