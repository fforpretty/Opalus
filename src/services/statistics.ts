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

export type WorkspaceStatistics = {
  project_counts: ProjectStatusCounts;
  chapter_count: number;
  total_word_count: number;
  knowledge_entry_count: number;
  relationship_count: number;
  projects: ProjectStatisticsSummary[];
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

export type WritingStatistics = {
  total_word_count: number;
  volume_count: number;
  chapter_count: number;
  chapters_by_status: ChapterStatusCounts;
  volumes: VolumeWordCount[];
  recent_chapters: RecentChapterStat[];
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
  pending_suggestion_count: number;
  entry_content_char_count: number;
};

export type ProjectStatistics = {
  project_id: string;
  project_name: string;
  status: ProjectStatus;
  writing: WritingStatistics;
  knowledge: KnowledgeStatistics;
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
