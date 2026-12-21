-- Groups the user has opened in a stage panel, per tracker and variant.
-- No row means closed, so every group starts closed.
CREATE TABLE open_groups (
  tracker_id TEXT NOT NULL REFERENCES trackers(id),
  variant_id TEXT NOT NULL,
  stage_id TEXT NOT NULL,
  group_id TEXT NOT NULL,
  PRIMARY KEY (tracker_id, variant_id, stage_id, group_id)
);
