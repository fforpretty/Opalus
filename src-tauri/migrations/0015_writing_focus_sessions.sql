-- User effective editing focus sessions (editor body changes only).
-- No FK to projects/chapters: deleting a project or chapter keeps history.

CREATE TABLE writing_focus_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    chapter_id TEXT NOT NULL,
    started_at TEXT NOT NULL,
    ended_at TEXT NOT NULL,
    active_seconds INTEGER NOT NULL,
    added_chars INTEGER NOT NULL DEFAULT 0,
    removed_chars INTEGER NOT NULL DEFAULT 0,
    local_day TEXT NOT NULL,
    status TEXT NOT NULL,
    CHECK (length(local_day) = 10),
    CHECK (active_seconds >= 0),
    CHECK (added_chars >= 0),
    CHECK (removed_chars >= 0),
    CHECK (status IN ('completed', 'interrupted'))
);

CREATE INDEX idx_writing_focus_sessions_day
    ON writing_focus_sessions (local_day);

CREATE INDEX idx_writing_focus_sessions_project_day
    ON writing_focus_sessions (project_id, local_day);

CREATE INDEX idx_writing_focus_sessions_ended
    ON writing_focus_sessions (ended_at DESC);
