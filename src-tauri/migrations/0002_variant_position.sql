-- Per-tracker display order of variants (the grid's columns).
ALTER TABLE tracker_variants ADD COLUMN position INTEGER NOT NULL DEFAULT 0;

-- Existing trackers keep the order they showed before (alphabetical).
UPDATE tracker_variants
SET position = (
  SELECT COUNT(*)
  FROM tracker_variants AS earlier
  WHERE earlier.tracker_id = tracker_variants.tracker_id
    AND earlier.variant_id < tracker_variants.variant_id
);
