/**
 * Per Agent chat session: knowledge entry context attaches (memory only).
 * Mirrors agentChapterAttach for Cursor-style default / chip focus.
 */

export type AgentKnowledgeAttach = {
  projectId: string;
  entryId: string;
  title: string;
};

export const MAX_AGENT_KNOWLEDGE_ATTACHES = 3;

export type AttachKnowledgeResult =
  | { ok: true; attaches: AgentKnowledgeAttach[] }
  | {
      ok: false;
      reason: "duplicate" | "max" | "empty_session";
      attaches: AgentKnowledgeAttach[];
    };

const attachesBySession = new Map<string, AgentKnowledgeAttach[]>();
const listeners = new Set<() => void>();

function notify(): void {
  for (const listener of listeners) {
    listener();
  }
}

function cloneList(sessionId: string): AgentKnowledgeAttach[] {
  return [...(attachesBySession.get(sessionId) ?? [])];
}

export function getKnowledgeAttaches(sessionId: string): AgentKnowledgeAttach[] {
  const id = sessionId.trim();
  if (!id) {
    return [];
  }
  return cloneList(id);
}

/**
 * Entries to inject on Agent submit. Explicit chips win; when none are
 * attached, optionally fall back to the Knowledge entry currently open
 * (caller passes current only when the prompt implies that document).
 */
export function resolveFocusedEntriesForSubmit(
  attached: readonly AgentKnowledgeAttach[],
  currentKnowledgeEntry: AgentKnowledgeAttach | null | undefined,
): AgentKnowledgeAttach[] {
  if (attached.length > 0) {
    return [...attached];
  }
  if (!currentKnowledgeEntry) {
    return [];
  }
  const projectId = currentKnowledgeEntry.projectId.trim();
  const entryId = currentKnowledgeEntry.entryId.trim();
  if (!projectId || !entryId) {
    return [];
  }
  return [
    {
      projectId,
      entryId,
      title: currentKnowledgeEntry.title.trim() || entryId,
    },
  ];
}

/**
 * Attach an entry to the session. Cross-project attach replaces the list.
 */
export function tryAttachKnowledgeEntry(
  sessionId: string,
  attach: AgentKnowledgeAttach,
): AttachKnowledgeResult {
  const id = sessionId.trim();
  if (!id) {
    return { ok: false, reason: "empty_session", attaches: [] };
  }
  const projectId = attach.projectId.trim();
  const entryId = attach.entryId.trim();
  const title = attach.title.trim() || entryId;
  if (!projectId || !entryId) {
    return { ok: false, reason: "empty_session", attaches: cloneList(id) };
  }

  const current = cloneList(id);
  if (current.some((item) => item.entryId === entryId)) {
    return { ok: false, reason: "duplicate", attaches: current };
  }

  const sameProject = current.every((item) => item.projectId === projectId);
  let next: AgentKnowledgeAttach[];
  if (current.length === 0 || sameProject) {
    if (current.length >= MAX_AGENT_KNOWLEDGE_ATTACHES) {
      return { ok: false, reason: "max", attaches: current };
    }
    next = [...current, { projectId, entryId, title }];
  } else {
    next = [{ projectId, entryId, title }];
  }

  attachesBySession.set(id, next);
  notify();
  return { ok: true, attaches: [...next] };
}

export function removeKnowledgeAttach(
  sessionId: string,
  entryId: string,
): AgentKnowledgeAttach[] {
  const id = sessionId.trim();
  if (!id) {
    return [];
  }
  const next = cloneList(id).filter((item) => item.entryId !== entryId);
  if (next.length === 0) {
    attachesBySession.delete(id);
  } else {
    attachesBySession.set(id, next);
  }
  notify();
  return next;
}

export function clearKnowledgeAttaches(sessionId: string): void {
  const id = sessionId.trim();
  if (!id) {
    return;
  }
  if (attachesBySession.delete(id)) {
    notify();
  }
}

export function clearAllKnowledgeAttaches(): void {
  if (attachesBySession.size === 0) {
    return;
  }
  attachesBySession.clear();
  notify();
}

export function removeKnowledgeAttachEverywhere(entryId: string): void {
  const target = entryId.trim();
  if (!target) {
    return;
  }
  let changed = false;
  for (const [sessionId, list] of attachesBySession) {
    const next = list.filter((item) => item.entryId !== target);
    if (next.length !== list.length) {
      changed = true;
      if (next.length === 0) {
        attachesBySession.delete(sessionId);
      } else {
        attachesBySession.set(sessionId, next);
      }
    }
  }
  if (changed) {
    notify();
  }
}

export function subscribeKnowledgeAttaches(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
