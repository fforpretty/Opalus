/** Idle threshold: gaps longer than this end the current focus session. */
export const FOCUS_IDLE_THRESHOLD_MS = 120_000;

export type FocusActivityKind = "chapter" | "knowledge" | "agent";

export type FocusSessionStatus = "completed" | "interrupted";

export type FocusPersistSegment = {
  activity_kind: FocusActivityKind;
  project_id: string | null;
  entity_id: string;
  started_at: string;
  ended_at: string;
  active_seconds: number;
  added_chars: number;
  removed_chars: number;
  local_day: string;
  status: FocusSessionStatus;
};

export type FocusEndReason = "idle" | "switch" | "leave" | "unload";

type FocusInterval = {
  wallStartMs: number;
  durationMs: number;
};

type DayChars = {
  added: number;
  removed: number;
};

export type OpenFocusSession = {
  activityKind: FocusActivityKind;
  projectId: string | null;
  entityId: string;
  /** Wall time of first counted change. */
  startedWallMs: number;
  lastMonoMs: number;
  lastWallMs: number;
  lastContent: string;
  intervals: FocusInterval[];
  charsByDay: Map<string, DayChars>;
};

export function unicodeCharCount(text: string): number {
  return Array.from(text).length;
}

export function localDayFromMs(wallMs: number): string {
  const date = new Date(wallMs);
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export function wallMsToIso(wallMs: number): string {
  return new Date(wallMs).toISOString();
}

/** Next local midnight strictly after `wallMs` (or equal if already midnight). */
export function startOfNextLocalDayMs(wallMs: number): number {
  const date = new Date(wallMs);
  const next = new Date(
    date.getFullYear(),
    date.getMonth(),
    date.getDate() + 1,
    0,
    0,
    0,
    0,
  );
  return next.getTime();
}

/**
 * Split a wall-clock interval into local-calendar-day buckets.
 * Duration is attributed by wall overlap; never invents negative time.
 */
export function allocateDurationByLocalDay(
  wallStartMs: number,
  durationMs: number,
): Map<string, number> {
  const out = new Map<string, number>();
  if (!Number.isFinite(durationMs) || durationMs <= 0) {
    return out;
  }
  let remaining = Math.floor(durationMs);
  let cursor = wallStartMs;
  for (let guard = 0; guard < 400 && remaining > 0; guard += 1) {
    const day = localDayFromMs(cursor);
    const nextMidnight = startOfNextLocalDayMs(cursor);
    const untilMidnight = Math.max(0, nextMidnight - cursor);
    const chunk = Math.min(remaining, untilMidnight > 0 ? untilMidnight : remaining);
    if (chunk <= 0) {
      break;
    }
    out.set(day, (out.get(day) ?? 0) + chunk);
    cursor += chunk;
    remaining -= chunk;
  }
  return out;
}

function addChars(map: Map<string, DayChars>, day: string, added: number, removed: number) {
  const current = map.get(day) ?? { added: 0, removed: 0 };
  current.added += Math.max(0, added);
  current.removed += Math.max(0, removed);
  map.set(day, current);
}

function charDelta(prev: string, next: string): { added: number; removed: number } {
  const prevN = unicodeCharCount(prev);
  const nextN = unicodeCharCount(next);
  if (nextN >= prevN) {
    return { added: nextN - prevN, removed: 0 };
  }
  return { added: 0, removed: prevN - nextN };
}

export type NoteContentChangeInput = {
  activityKind: FocusActivityKind;
  projectId: string | null;
  entityId: string;
  /** Content fingerprint before this change (for first-edit char deltas). */
  previousContent: string;
  content: string;
  monoMs: number;
  wallMs: number;
  idleThresholdMs?: number;
};

export type NoteContentChangeResult = {
  session: OpenFocusSession | null;
  /** Sessions closed by idle split before opening the new one. */
  closed: FocusPersistSegment[];
};

function sameTarget(session: OpenFocusSession, input: NoteContentChangeInput): boolean {
  return (
    session.activityKind === input.activityKind &&
    session.projectId === input.projectId &&
    session.entityId === input.entityId
  );
}

/**
 * Apply a user-driven content/activity change. Identical content is ignored.
 * Gaps above the idle threshold close the prior session and start a new one.
 */
export function noteContentChange(
  session: OpenFocusSession | null,
  input: NoteContentChangeInput,
): NoteContentChangeResult {
  const idleMs = input.idleThresholdMs ?? FOCUS_IDLE_THRESHOLD_MS;
  if (session && input.content === session.lastContent) {
    return { session, closed: [] };
  }

  if (input.content === input.previousContent) {
    return { session, closed: [] };
  }

  if (!session) {
    const charsByDay = new Map<string, DayChars>();
    const day = localDayFromMs(input.wallMs);
    const delta = charDelta(input.previousContent, input.content);
    addChars(charsByDay, day, delta.added, delta.removed);
    return {
      session: {
        activityKind: input.activityKind,
        projectId: input.projectId,
        entityId: input.entityId,
        startedWallMs: input.wallMs,
        lastMonoMs: input.monoMs,
        lastWallMs: input.wallMs,
        lastContent: input.content,
        intervals: [],
        charsByDay,
      },
      closed: [],
    };
  }

  const gapMono = input.monoMs - session.lastMonoMs;
  if (!Number.isFinite(gapMono) || gapMono < 0) {
    const closed = closeOpenSession(session, input.wallMs, "interrupted");
    const next = noteContentChange(null, input);
    return { session: next.session, closed: [...closed, ...next.closed] };
  }

  const targetMatches = sameTarget(session, input);
  if (!targetMatches || gapMono > idleMs) {
    const closed = closeOpenSession(
      session,
      session.lastWallMs,
      targetMatches ? "completed" : "interrupted",
    );
    const next = noteContentChange(null, input);
    return { session: next.session, closed: [...closed, ...next.closed] };
  }

  const durationMs = gapMono;
  const nextIntervals = [
    ...session.intervals,
    { wallStartMs: session.lastWallMs, durationMs },
  ];
  const delta = charDelta(session.lastContent, input.content);
  const charsByDay = new Map(session.charsByDay);
  addChars(
    charsByDay,
    localDayFromMs(input.wallMs),
    delta.added,
    delta.removed,
  );

  return {
    session: {
      ...session,
      lastMonoMs: input.monoMs,
      lastWallMs: input.wallMs,
      lastContent: input.content,
      intervals: nextIntervals,
      charsByDay,
    },
    closed: [],
  };
}

/**
 * End an open session at `endedWallMs` (usually last activity time for idle;
 * for leave/switch may still use last activity wall time).
 */
export function closeOpenSession(
  session: OpenFocusSession,
  endedWallMs: number,
  status: FocusSessionStatus,
): FocusPersistSegment[] {
  const ended = Math.max(endedWallMs, session.lastWallMs);
  const activeByDay = new Map<string, number>();
  for (const interval of session.intervals) {
    const parts = allocateDurationByLocalDay(
      interval.wallStartMs,
      interval.durationMs,
    );
    for (const [day, ms] of parts) {
      activeByDay.set(day, (activeByDay.get(day) ?? 0) + ms);
    }
  }

  const startDay = localDayFromMs(session.startedWallMs);
  if (!activeByDay.has(startDay) && session.charsByDay.size > 0) {
    activeByDay.set(startDay, 0);
  }
  for (const day of session.charsByDay.keys()) {
    if (!activeByDay.has(day)) {
      activeByDay.set(day, 0);
    }
  }

  const days = [...activeByDay.keys()].sort();
  if (days.length === 0) {
    return [
      {
        activity_kind: session.activityKind,
        project_id: session.projectId,
        entity_id: session.entityId,
        started_at: wallMsToIso(session.startedWallMs),
        ended_at: wallMsToIso(ended),
        active_seconds: 0,
        added_chars: 0,
        removed_chars: 0,
        local_day: startDay,
        status,
      },
    ];
  }

  return days.map((day) => {
    const ms = activeByDay.get(day) ?? 0;
    const chars = session.charsByDay.get(day) ?? { added: 0, removed: 0 };
    const dayStartWall = session.startedWallMs;
    const segmentStarted = Math.max(dayStartWall, localDayStartMs(day));
    const segmentEnded = Math.min(ended, localDayEndExclusiveMs(day) - 1);
    return {
      activity_kind: session.activityKind,
      project_id: session.projectId,
      entity_id: session.entityId,
      started_at: wallMsToIso(
        day === startDay ? session.startedWallMs : segmentStarted,
      ),
      ended_at: wallMsToIso(
        day === days[days.length - 1]
          ? ended
          : Math.max(segmentStarted, segmentEnded),
      ),
      active_seconds: Math.max(0, Math.floor(ms / 1000)),
      added_chars: chars.added,
      removed_chars: chars.removed,
      local_day: day,
      status,
    };
  });
}

function localDayStartMs(day: string): number {
  const [y, m, d] = day.split("-").map(Number);
  return new Date(y!, m! - 1, d!, 0, 0, 0, 0).getTime();
}

function localDayEndExclusiveMs(day: string): number {
  const [y, m, d] = day.split("-").map(Number);
  return new Date(y!, m! - 1, d! + 1, 0, 0, 0, 0).getTime();
}

export function statusForEndReason(reason: FocusEndReason): FocusSessionStatus {
  return reason === "idle" ? "completed" : "interrupted";
}
