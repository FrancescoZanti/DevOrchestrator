-- A stale dashboard must never target a newly registered project by a reused ID.
CREATE TABLE projects_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    path TEXT NOT NULL UNIQUE
);
INSERT INTO projects_new (id, name, path) SELECT id, name, path FROM projects;
DROP TABLE projects;
ALTER TABLE projects_new RENAME TO projects;
