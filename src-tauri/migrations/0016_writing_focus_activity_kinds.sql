-- Extend focus sessions for knowledge editing and Agent chat.
-- Rebuild: activity_kind + entity_id; project_id nullable (unbound Agent).

CREATE TABLE writing_focus_sessions_new (
    id TEXT PRIMARY KEY NOT NULL,
    activity_kind TEXT NOT NULL,
    project_id TEXT,
    entity_id TEXT NOT NULL,
    started_at TEXT NOT NULL,
    ended_at TEXT NOT NULL,
    active_seconds INTEGER NOT NULL,
    added_chars INTEGER NOT NULL DEFAULT 0,
    removed_chars INTEGER NOT NULL DEFAULT 0,
    local_day TEXT NOT NULL,
    status TEXT NOT NULL,
    CHECK (activity_kind IN ('chapter', 'knowledge', 'agent')),
    CHECK (length(local_day) = 10),
    CHECK (active_seconds >= 0),
    CHECK (added_chars >= 0),
    CHECK (removed_chars >= 0),
    CHECK (status IN ('completed', 'interrupted'))
);

INSERT INTO writing_focus_sessions_new (
    id, activity_kind, project_id, entity_id, started_at, ended_at,
    active_seconds, added_chars, removed_chars, local_day, status
)
SELECT
    id,
    'chapter',
    project_id,
    chapter_id,
    started_at,
    ended_at,
    active_seconds,
    added_chars,
    removed_chars,
    local_day,
    status
FROM writing_focus_sessions;

DROP TABLE writing_focus_sessions;

ALTER TABLE writing_focus_sessions_new RENAME TO writing_focus_sessions;

CREATE INDEX idx_writing_focus_sessions_day
    ON writing_focus_sessions (local_day);

CREATE INDEX idx_writing_focus_sessions_project_day
    ON writing_focus_sessions (project_id, local_day);

CREATE INDEX idx_writing_focus_sessions_ended
    ON writing_focus_sessions (ended_at DESC);

CREATE INDEX idx_writing_focus_sessions_kind_day
    ON writing_focus_sessions (activity_kind, local_day);
