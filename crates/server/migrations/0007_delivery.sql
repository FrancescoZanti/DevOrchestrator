ALTER TABLE runs ADD COLUMN kind TEXT NOT NULL DEFAULT 'review' CHECK(kind IN ('review','change','plan'));
ALTER TABLE runs ADD COLUMN depends_on INTEGER REFERENCES runs(id);
CREATE INDEX task_state ON tasks(project_id,status);
CREATE INDEX run_dependencies ON runs(depends_on);
CREATE TABLE changes (
    run_id INTEGER PRIMARY KEY REFERENCES runs(id),
    base TEXT NOT NULL,
    tree TEXT NOT NULL,
    patch TEXT NOT NULL,
    review TEXT NOT NULL,
    decision TEXT NOT NULL DEFAULT 'pending' CHECK(decision IN ('pending','accepted','rejected')),
    commit_id TEXT
);
CREATE TABLE task_dependencies (
    task_id INTEGER PRIMARY KEY REFERENCES tasks(id) ON DELETE CASCADE,
    prerequisite INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    CHECK (prerequisite < task_id)
);
CREATE TRIGGER protect_pending_changes BEFORE DELETE ON projects
WHEN EXISTS(SELECT 1 FROM changes c JOIN runs r ON r.id=c.run_id WHERE r.project_id=OLD.id AND c.decision='pending' AND r.state='succeeded')
BEGIN SELECT RAISE(ABORT,'Resolve pending changes first'); END;
CREATE TRIGGER protect_pending_path BEFORE UPDATE OF path ON projects
WHEN NEW.path != OLD.path AND EXISTS(SELECT 1 FROM runs r LEFT JOIN changes c ON r.id=c.run_id WHERE project_id=OLD.id AND (r.finished_at IS NULL OR (r.state='succeeded' AND c.decision='pending')))
BEGIN SELECT RAISE(ABORT,'Resolve pending changes first'); END;
