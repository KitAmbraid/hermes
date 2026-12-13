-- One free-text note per tracker and stage, e.g. which chest holds the materials.
CREATE TABLE stage_notes (
  tracker_id TEXT NOT NULL REFERENCES trackers(id),
  stage_id TEXT NOT NULL,
  text TEXT NOT NULL,
  PRIMARY KEY (tracker_id, stage_id)
);
