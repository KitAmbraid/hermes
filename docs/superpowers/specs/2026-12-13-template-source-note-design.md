# Templating in objective source and note

## Intent

Objective `name` is resolved against the variant's attrs (`{path}` templates);
`source` and `note` are passed through verbatim. The leveling pack
(`packs/ffxiv-leveling.yaml`) needs per-job quest givers and hints, written as
`source: '{quests.c1.source}'` and `note: '{quests.c1.note}'`, so both fields
must be resolved the same way as `name`.

## Goals / non-goals

- Goal: `source` and `note` resolve `{path}` templates per variant, exactly
  like `name`.
- Non-goal: validating template paths (no field is validated today).
- Anti-goal: silently hiding a source or note whose path doesn't resolve.

## Approaches

1. **Reuse `resolve_template` in `build_objective_view` (chosen).** Same
   resolver, same behaviour as `name`: an unresolved `{path}` stays literal,
   so pack mistakes are visible.
2. Resolve, but drop a source/note that doesn't resolve. Rejected: it differs
   from `name` and hides pack errors.

## Design

- In `src-tauri/src/view.rs` `build_objective_view`, set
  `source` and `note` to `objective.<field>.as_deref().map(|s| resolve_template(s, &variant.attrs))`.
- Test: a variant with `quests.c1.source` / `quests.c1.note` attrs gets both
  resolved; an unresolved path stays literal.
- Unchanged: pack format, validator, diff (it compares raw template text,
  and source/note edits stay cosmetic), frontend (displays strings only).
