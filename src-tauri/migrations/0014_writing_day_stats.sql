-- Daily writing activity aggregates (Unicode char length deltas on save).
-- No FK to projects: deleting a project keeps historical activity rows.

CREATE TABLE writing_day_stats (
    day TEXT NOT NULL,
    project_id TEXT NOT NULL,
    chars_added INTEGER NOT NULL DEFAULT 0,
    chars_removed INTEGER NOT NULL DEFAULT 0,
    net_chars INTEGER NOT NULL DEFAULT 0,
    save_events INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, project_id),
    CHECK (length(day) = 10),
    CHECK (chars_added >= 0),
    CHECK (chars_removed >= 0)
);

CREATE INDEX idx_writing_day_stats_day ON writing_day_stats (day);
CREATE INDEX idx_writing_day_stats_project_day
    ON writing_day_stats (project_id, day);
