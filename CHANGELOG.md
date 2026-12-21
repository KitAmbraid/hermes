# Changelog

All notable changes to Hermes are listed here. Hermes is on 0.y.z, so a minor
version can contain breaking changes; they are listed first.

## [Unreleased]

## [0.4.0] - 2026-12-21

### Breaking changes

- **Pack files: groups are steps of `type: group`.** A stage no longer has a
  separate `groups:` list; groups go in `objectives:` alongside the other steps,
  in any order. To convert a pack, rename each stage's `groups:` to
  `objectives:` (or move its entries into the existing `objectives:` list) and
  add `type: group` to each group. Keep the ids and saved progress carries over.
  Packs that still use `groups:` fail to load, with the hint "Move each group
  into objectives: with type: group."
- A step and a group in the same stage can no longer share an id.

### Added

- **Steps and groups in any order:** the stage panel shows them as the pack
  lists them.
- **Collapsible groups:** groups start closed. Whether each is open is remembered
  per tracker and variant.
- **Mark all done for a group:** each group has its own button, next to its
  progress count.
- **Automatic updates:** at startup, Hermes checks for a new version and
  offers to install it, showing what changed. The AppImage and Windows
  installers update in place and restart; .deb and .rpm installs get a link
  to download the new version. Copies older than this version have to be
  updated by hand once.

## [0.3.0] - 2026-12-14

### Breaking changes

- **Pack files: `slot_rule` is renamed `type`.** Packs that still say
  `slot_rule: variants` no longer load; the Packs page shows the file as failed
  with the hint "Rename slot_rule: to type:.".
- **Pack files: the `gauge` step type is gone; use `counter`.** The two always
  behaved the same. Packs with `type: gauge` steps fail validation with the
  usual unknown-type error until they are changed by hand.
- **Pack updates can't change a pack's type.** Updating a `variants` pack with a
  `kanban` file of the same id (or the reverse) is refused; add it under a new
  id instead.

### Added

- **Kanban packs** (`type: kanban`): packs with stages and no variants, such as
  Coral Island research. Their trackers show a board with four columns, Locked,
  Not started, In progress and Done. Each card moves on its own as you make
  progress, and clicking it opens the stage's steps.
- **Stage notes:** each stage of a kanban tracker can have a free-text note (for
  example, which chest holds the materials). You edit it in the stage panel and
  it shows on the card. Locked stages open read-only.
- **`requires` lists:** a stage can require several stages and stays locked until
  all of them are done. This works in both pack types.
- **Counter steps have a checkbox:** one click sets the counter to its target,
  and another click resets it to 0.
- **The pack picker groups packs by game.**
- **Trackers page:**
  - Trackers are grouped by game, with a count per game. Trackers whose pack is
    missing get their own "Pack missing" section at the top.
  - Each tracker shows a small ring with its percent done.
  - A "⋯" menu on every tracker can delete it, after a confirmation.
  - New tracker opens in a dialog. The name is optional and defaults to the
    pack's name.

### Fixed

- The primary buttons (Add pack on the Packs page and on the missing-pack
  banner, and the dialog confirm buttons) no longer go grey or see-through on
  hover.
- The selected kanban card's highlight ring stays inside its column.

### Upgrading

The database gains a `stage_notes` table on first launch; existing trackers and
progress are kept. Edit any of your own pack files that use `slot_rule:` or
`type: gauge` (see Breaking changes).

[0.3.0]: https://github.com/KitAmbraid/hermes/compare/v0.2.0...v0.3.0
