CREATE TABLE trackers (
  id TEXT PRIMARY KEY,
  pack_id TEXT NOT NULL,
  name TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE tracker_variants (
  tracker_id TEXT NOT NULL REFERENCES trackers(id),
  variant_id TEXT NOT NULL,
  PRIMARY KEY (tracker_id, variant_id)
);

CREATE TABLE objective_progress (
  tracker_id TEXT NOT NULL REFERENCES trackers(id),
  variant_id TEXT NOT NULL,
  stage_id TEXT NOT NULL,
  group_id TEXT NOT NULL DEFAULT '',
  objective_id TEXT NOT NULL,
  value INTEGER NOT NULL,
  PRIMARY KEY (tracker_id, variant_id, stage_id, group_id, objective_id)
);
