/** Idle gap (ms) that ends a writing focus session. */
export const FOCUS_IDLE_THRESHOLD_STORAGE_KEY = "opalus.focus.idleThresholdMs";

export const FOCUS_IDLE_THRESHOLD_PRESETS_MS = [
  60_000, 120_000, 300_000, 600_000,
] as const;

export type FocusIdleThresholdMs =
  (typeof FOCUS_IDLE_THRESHOLD_PRESETS_MS)[number];

/** Keep in sync with default `FOCUS_IDLE_THRESHOLD_MS` in writingFocusSession. */
export const DEFAULT_FOCUS_IDLE_THRESHOLD_MS: FocusIdleThresholdMs = 120_000;

let focusIdleThresholdMs: FocusIdleThresholdMs = DEFAULT_FOCUS_IDLE_THRESHOLD_MS;
const listeners = new Set<(ms: FocusIdleThresholdMs) => void>();

export function isFocusIdleThresholdMs(
  value: number,
): value is FocusIdleThresholdMs {
  return (FOCUS_IDLE_THRESHOLD_PRESETS_MS as readonly number[]).includes(value);
}

export function getFocusIdleThresholdMs(): FocusIdleThresholdMs {
  return focusIdleThresholdMs;
}

export function setFocusIdleThresholdMsState(ms: FocusIdleThresholdMs): void {
  if (focusIdleThresholdMs === ms) {
    return;
  }
  focusIdleThresholdMs = ms;
  for (const listener of listeners) {
    listener(ms);
  }
}

export function subscribeFocusIdleThresholdMs(
  listener: (ms: FocusIdleThresholdMs) => void,
): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function readStoredFocusIdleThresholdMs(
  storage: Pick<Storage, "getItem"> | null = typeof localStorage !== "undefined"
    ? localStorage
    : null,
): FocusIdleThresholdMs | null {
  if (!storage) {
    return null;
  }
  try {
    const raw = storage.getItem(FOCUS_IDLE_THRESHOLD_STORAGE_KEY);
    if (raw == null) {
      return null;
    }
    const parsed = Number(raw);
    if (Number.isFinite(parsed) && isFocusIdleThresholdMs(parsed)) {
      return parsed;
    }
  } catch {
    // ignore
  }
  return null;
}

export function writeStoredFocusIdleThresholdMs(
  ms: FocusIdleThresholdMs,
  storage: Pick<Storage, "setItem"> | null = typeof localStorage !== "undefined"
    ? localStorage
    : null,
): void {
  if (!storage) {
    return;
  }
  try {
    storage.setItem(FOCUS_IDLE_THRESHOLD_STORAGE_KEY, String(ms));
  } catch {
    // ignore
  }
}

export function resolveInitialFocusIdleThresholdMs(
  storage: Pick<Storage, "getItem"> | null = typeof localStorage !== "undefined"
    ? localStorage
    : null,
): FocusIdleThresholdMs {
  return readStoredFocusIdleThresholdMs(storage) ?? DEFAULT_FOCUS_IDLE_THRESHOLD_MS;
}

export function setAndPersistFocusIdleThresholdMs(
  ms: FocusIdleThresholdMs,
): void {
  writeStoredFocusIdleThresholdMs(ms);
  setFocusIdleThresholdMsState(ms);
}

export function bootstrapFocusIdleThresholdPreference(): FocusIdleThresholdMs {
  const ms = resolveInitialFocusIdleThresholdMs();
  setFocusIdleThresholdMsState(ms);
  return ms;
}
