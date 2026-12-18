use serde::{Deserialize, Serialize};

use crate::models::{ChapterStatus, ProjectStatus};

#[derive(Debug, Clone, Serialize)]
pub struct ProjectStatusCounts {
    pub active: i64,
    pub on_hold: i64,
    pub completed: i64,
    pub archived: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChapterStatusCounts {
    pub draft: i64,
    pub in_progress: i64,
    pub completed: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectStatisticsSummary {
    pub project_id: String,
    pub project_name: String,
    pub status: ProjectStatus,
    pub chapter_count: i64,
    pub word_count: i64,
    pub knowledge_entry_count: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActivityPeriodTotals {
    pub chars_added: i64,
    pub chars_removed: i64,
    pub net_chars: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WritingDayPoint {
    pub day: String,
    pub chars_added: i64,
    pub chars_removed: i64,
    pub net_chars: i64,
    /// True when a stored activity row exists for this day (even if all zeros).
    pub recorded: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct WritingActivityStats {
    /// Local calendar day used for "today" / range anchors (`YYYY-MM-DD`).
    pub as_of_day: String,
    pub today: ActivityPeriodTotals,
    /// Calendar week Monday..as_of_day (local).
    pub week: ActivityPeriodTotals,
    /// Calendar month 1st..as_of_day (local).
    pub month: ActivityPeriodTotals,
    /// Distinct days with any recorded writing activity since tracking began.
    pub active_days: i64,
    pub series_7: Vec<WritingDayPoint>,
    pub series_30: Vec<WritingDayPoint>,
    pub series_90: Vec<WritingDayPoint>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PersistWritingFocusSegmentInput {
    pub activity_kind: String,
    pub project_id: Option<String>,
    pub entity_id: String,
    pub started_at: String,
    pub ended_at: String,
    pub active_seconds: i64,
    pub added_chars: i64,
    pub removed_chars: i64,
    pub local_day: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FocusPeriodTotals {
    pub active_seconds: i64,
    pub session_count: i64,
    pub avg_session_seconds: i64,
    pub max_session_seconds: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FocusDayPoint {
    pub day: String,
    pub active_seconds: i64,
    pub session_count: i64,
    /// True when at least one focus session row exists for this day.
    pub recorded: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FocusRecentSession {
    pub id: String,
    pub activity_kind: String,
    pub project_id: Option<String>,
    pub entity_id: String,
    pub started_at: String,
    pub ended_at: String,
    pub active_seconds: i64,
    pub status: String,
    pub local_day: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WritingFocusStats {
    pub as_of_day: String,
    pub today: FocusPeriodTotals,
    pub week: FocusPeriodTotals,
    pub month: FocusPeriodTotals,
    /// Distinct local days with active_seconds > 0 since tracking began.
    pub active_days: i64,
    pub series_7: Vec<FocusDayPoint>,
    pub series_30: Vec<FocusDayPoint>,
    pub series_90: Vec<FocusDayPoint>,
    pub recent_sessions: Vec<FocusRecentSession>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkspaceStatistics {
    pub project_counts: ProjectStatusCounts,
    pub chapter_count: i64,
    pub total_word_count: i64,
    pub knowledge_entry_count: i64,
    pub relationship_count: i64,
    pub projects: Vec<ProjectStatisticsSummary>,
    pub activity: WritingActivityStats,
    pub focus: WritingFocusStats,
}

#[derive(Debug, Clone, Serialize)]
pub struct VolumeWordCount {
    pub volume_id: String,
    pub volume_title: String,
    pub chapter_count: i64,
    pub word_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecentChapterStat {
    pub id: String,
    pub title: String,
    pub volume_id: String,
    pub word_count: i64,
    pub status: ChapterStatus,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChapterWordExtreme {
    pub id: String,
    pub title: String,
    pub word_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChapterWordBucket {
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WritingStatistics {
    pub total_word_count: i64,
    pub volume_count: i64,
    pub chapter_count: i64,
    pub chapters_by_status: ChapterStatusCounts,
    pub volumes: Vec<VolumeWordCount>,
    pub recent_chapters: Vec<RecentChapterStat>,
    pub longest_chapter: Option<ChapterWordExtreme>,
    pub shortest_chapter: Option<ChapterWordExtreme>,
    pub chapter_word_buckets: Vec<ChapterWordBucket>,
}

#[derive(Debug, Clone, Serialize)]
pub struct KnowledgeTypeCount {
    pub type_id: String,
    pub type_name: String,
    pub is_builtin: bool,
    pub entry_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct KnowledgeStatistics {
    pub entry_count: i64,
    pub by_type: Vec<KnowledgeTypeCount>,
    pub tag_count: i64,
    pub tagged_entry_count: i64,
    pub relationship_count: i64,
    pub chapter_entry_relationship_count: i64,
    pub pending_suggestion_count: i64,
    pub entry_content_char_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectStatistics {
    pub project_id: String,
    pub project_name: String,
    pub status: ProjectStatus,
    pub writing: WritingStatistics,
    pub knowledge: KnowledgeStatistics,
    pub activity: WritingActivityStats,
    pub focus: WritingFocusStats,
}
