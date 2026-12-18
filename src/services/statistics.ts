import { invokeCommand } from "./tauri";
import type { ProjectStatus } from "../types/project";

export type ProjectStatusCounts = {
  active: number;
  on_hold: number;
  completed: number;
  archived: number;
};

export type ChapterStatusCounts = {
  draft: number;
  in_progress: number;
  completed: number;
};

export type ProjectStatisticsSummary = {
  project_id: string;
  project_name: string;
  status: ProjectStatus;
  chapter_count: number;
  word_count: number;
  knowledge_entry_count: number;
  updated_at: string;
};

export type ActivityPeriodTotals = {
  chars_added: number;
  chars_removed: number;
  net_chars: number;
};

export type WritingDayPoint = {
  day: string;
  chars_added: number;
  chars_removed: number;
  net_chars: number;
  recorded: boolean;
};

export type WritingActivityStats = {
  as_of_day: string;
  today: ActivityPeriodTotals;
  week: ActivityPeriodTotals;
  month: ActivityPeriodTotals;
  active_days: number;
  series_7: WritingDayPoint[];
  series_30: WritingDayPoint[];
  series_90: WritingDayPoint[];
};

export type FocusPeriodTotals = {
  active_seconds: number;
  session_count: number;
  avg_session_seconds: number;
  max_session_seconds: number;
};

export type FocusDayPoint = {
  day: string;
  active_seconds: number;
  session_count: number;
  recorded: boolean;
};

export type FocusRecentSession = {
  id: string;
  activity_kind: string;
  project_id: string | null;
  entity_id: string;
  started_at: string;
  ended_at: string;
  active_seconds: number;
  status: string;
  local_day: string;
};

export type WritingFocusStats = {
  as_of_day: string;
  today: FocusPeriodTotals;
  week: FocusPeriodTotals;
  month: FocusPeriodTotals;
  active_days: number;
  series_7: FocusDayPoint[];
  series_30: FocusDayPoint[];
  series_90: FocusDayPoint[];
  recent_sessions: FocusRecentSession[];
};

export type PersistWritingFocusSegmentInput = {
  activity_kind: "chapter" | "knowledge" | "agent";
  project_id: string | null;
  entity_id: string;
  started_at: string;
  ended_at: string;
  active_seconds: number;
  added_chars: number;
  removed_chars: number;
  local_day: string;
  status: "completed" | "interrupted";
};

export type WorkspaceStatistics = {
  project_counts: ProjectStatusCounts;
  chapter_count: number;
  total_word_count: number;
  knowledge_entry_count: number;
  relationship_count: number;
  projects: ProjectStatisticsSummary[];
  activity: WritingActivityStats;
  focus: WritingFocusStats;
};

export type VolumeWordCount = {
  volume_id: string;
  volume_title: string;
  chapter_count: number;
  word_count: number;
};

export type RecentChapterStat = {
  id: string;
  title: string;
  volume_id: string;
  word_count: number;
  status: "draft" | "in_progress" | "completed";
  updated_at: string;
};

export type ChapterWordExtreme = {
  id: string;
  title: string;
  word_count: number;
};

export type ChapterWordBucket = {
  label: string;
  count: number;
};

export type WritingStatistics = {
  total_word_count: number;
  volume_count: number;
  chapter_count: number;
  chapters_by_status: ChapterStatusCounts;
  volumes: VolumeWordCount[];
  recent_chapters: RecentChapterStat[];
  longest_chapter: ChapterWordExtreme | null;
  shortest_chapter: ChapterWordExtreme | null;
  chapter_word_buckets: ChapterWordBucket[];
};

export type KnowledgeTypeCount = {
  type_id: string;
  type_name: string;
  is_builtin: boolean;
  entry_count: number;
};

export type KnowledgeStatistics = {
  entry_count: number;
  by_type: KnowledgeTypeCount[];
  tag_count: number;
  tagged_entry_count: number;
  relationship_count: number;
  chapter_entry_relationship_count: number;
  pending_suggestion_count: number;
  entry_content_char_count: number;
};

export type ProjectStatistics = {
  project_id: string;
  project_name: string;
  status: ProjectStatus;
  writing: WritingStatistics;
  knowledge: KnowledgeStatistics;
  activity: WritingActivityStats;
  focus: WritingFocusStats;
};

export function getWorkspaceStatistics(): Promise<WorkspaceStatistics> {
  return invokeCommand<WorkspaceStatistics>("get_workspace_statistics");
}

export function getProjectStatistics(
  projectId: string,
): Promise<ProjectStatistics> {
  return invokeCommand<ProjectStatistics>("get_project_statistics", {
    projectId,
  });
}

export function persistWritingFocusSegments(
  segments: PersistWritingFocusSegmentInput[],
): Promise<void> {
  return invokeCommand<void>("persist_writing_focus_segments", { segments });
}
