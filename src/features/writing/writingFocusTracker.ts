import {
  getFocusIdleThresholdMs,
  subscribeFocusIdleThresholdMs,
} from "../../preferences/focusIdleThresholdStore";
import { persistWritingFocusSegments } from "../../services/statistics";
import { computeFocusScore } from "./focusScore";
import {
  closeOpenSession,
  noteContentChange,
  statusForEndReason,
  type FocusActivityKind,
  type FocusEndReason,
  type FocusPersistSegment,
  type OpenFocusSession,
} from "./writingFocusSession";

export type NoteActivityInput = {
  activityKind: FocusActivityKind;
  projectId: string | null;
  entityId: string;
  previousContent: string;
  content: string;
};

/** @deprecated Prefer noteActivity; kept for chapter editor call sites. */
type NoteBodyChangeInput = {
  projectId: string;
  chapterId: string;
  previousContent: string;
  content: string;
};

export type FocusLiveSnapshot = {
  hasSession: boolean;
  lastMonoMs: number | null;
  score: number;
};

type FocusLiveListener = () => void;

let openSession: OpenFocusSession | null = null;
let idleTimer: ReturnType<typeof setTimeout> | null = null;
let persistChain: Promise<void> = Promise.resolve();
let unloadBound = false;
const liveListeners = new Set<FocusLiveListener>();

function nowMonoMs(): number {
  return typeof performance !== "undefined" &&
    typeof performance.now === "function"
    ? performance.now()
    : Date.now();
}

function notifyLiveListeners() {
  for (const listener of liveListeners) {
    listener();
  }
}

function clearIdleTimer() {
  if (idleTimer != null) {
    clearTimeout(idleTimer);
    idleTimer = null;
  }
}

function scheduleIdleEnd() {
  clearIdleTimer();
  if (!openSession) {
    return;
  }
  const thresholdMs = getFocusIdleThresholdMs();
  const elapsed = nowMonoMs() - openSession.lastMonoMs;
  const remaining = Math.max(
    0,
    thresholdMs - (Number.isFinite(elapsed) ? elapsed : 0),
  );
  idleTimer = setTimeout(() => {
    idleTimer = null;
    void endSession("idle");
  }, remaining);
}

let idleThresholdUnsub: (() => void) | null = null;

function ensureIdleThresholdSubscription() {
  if (idleThresholdUnsub || typeof window === "undefined") {
    return;
  }
  idleThresholdUnsub = subscribeFocusIdleThresholdMs(() => {
    scheduleIdleEnd();
    notifyLiveListeners();
  });
}

function enqueuePersist(segments: FocusPersistSegment[]) {
  if (segments.length === 0) {
    return;
  }
  persistChain = persistChain
    .then(async () => {
      await persistWritingFocusSegments(segments);
    })
    .catch(() => {
      // Focus persistence must not break editing; drop failed batch.
    });
}

function ensureUnloadHook() {
  if (unloadBound || typeof window === "undefined") {
    return;
  }
  unloadBound = true;
  const flush = () => {
    void endSession("unload");
  };
  window.addEventListener("pagehide", flush);
  window.addEventListener("beforeunload", flush);
}

export function getFocusLiveSnapshot(nowMs: number = nowMonoMs()): FocusLiveSnapshot {
  const hasSession = openSession != null;
  const lastMonoMs = openSession?.lastMonoMs ?? null;
  return {
    hasSession,
    lastMonoMs,
    score: computeFocusScore(
      hasSession,
      lastMonoMs,
      nowMs,
      getFocusIdleThresholdMs(),
    ),
  };
}

export function subscribeFocusLive(listener: FocusLiveListener): () => void {
  liveListeners.add(listener);
  return () => {
    liveListeners.delete(listener);
  };
}

/**
 * Record user-driven activity (chapter body, knowledge draft, or Agent composer).
 * Programmatic hydrates/loads must not call this. Identical content is ignored.
 */
export function noteActivity(input: NoteActivityInput): void {
  ensureUnloadHook();
  ensureIdleThresholdSubscription();
  if (!input.entityId || input.content === input.previousContent) {
    return;
  }

  const monoMs = nowMonoMs();
  const wallMs = Date.now();

  const result = noteContentChange(openSession, {
    activityKind: input.activityKind,
    projectId: input.projectId,
    entityId: input.entityId,
    previousContent: input.previousContent,
    content: input.content,
    monoMs,
    wallMs,
    idleThresholdMs: getFocusIdleThresholdMs(),
  });
  openSession = result.session;
  enqueuePersist(result.closed);
  scheduleIdleEnd();
  notifyLiveListeners();
}

/** Chapter editor convenience wrapper. */
export function noteBodyChange(input: NoteBodyChangeInput): void {
  noteActivity({
    activityKind: "chapter",
    projectId: input.projectId,
    entityId: input.chapterId,
    previousContent: input.previousContent,
    content: input.content,
  });
}

/** End the current focus session (switch, leave, idle, unload). */
export function endSession(reason: FocusEndReason): void {
  clearIdleTimer();
  const session = openSession;
  openSession = null;
  if (session) {
    const status = statusForEndReason(reason);
    const segments = closeOpenSession(session, session.lastWallMs, status);
    enqueuePersist(segments);
  }
  notifyLiveListeners();
}

/** Test helper — reset singleton state. */
export function __resetWritingFocusTrackerForTests(): void {
  clearIdleTimer();
  openSession = null;
  persistChain = Promise.resolve();
  liveListeners.clear();
}

export function __getOpenFocusSessionForTests(): OpenFocusSession | null {
  return openSession;
}
