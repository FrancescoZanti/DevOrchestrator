CREATE TABLE runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id INTEGER NOT NULL,
    project_id INTEGER NOT NULL,
    path TEXT NOT NULL,
    prompt TEXT NOT NULL,
    provider TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('pending','queued','running','cancelling','cancelled','rejected','failed','succeeded','timed_out','interrupted')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    approved_at TEXT,
    started_at TEXT,
    finished_at TEXT,
    exit_code INTEGER,
    detail TEXT,
    queue_order INTEGER
);
CREATE UNIQUE INDEX one_active_run ON runs(task_id) WHERE state IN ('pending','queued','running','cancelling');
CREATE INDEX ready_runs ON runs(state,queue_order);
CREATE TABLE run_logs (
    id INTEGER PRIMARY KEY,
    run_id INTEGER NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    channel TEXT NOT NULL,
    content TEXT NOT NULL
);
CREATE INDEX logs_by_run ON run_logs(run_id,id);
CREATE TRIGGER prevent_active_removal BEFORE DELETE ON projects
WHEN EXISTS(SELECT 1 FROM runs WHERE project_id=OLD.id AND state IN ('pending','queued','running','cancelling'))
BEGIN SELECT RAISE(ABORT,'Active runs must be cancelled first'); END;
