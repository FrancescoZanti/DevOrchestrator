ALTER TABLE runs ADD COLUMN mode TEXT NOT NULL DEFAULT 'assisted'
    CHECK (mode IN ('assisted', 'autonomous'));
ALTER TABLE runs ADD COLUMN usage_json TEXT;
CREATE INDEX run_history ON runs(finished_at, id);
