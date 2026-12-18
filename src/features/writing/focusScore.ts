import { FOCUS_IDLE_THRESHOLD_MS } from "./writingFocusSession";

/**
 * Live continuity pulse: 100 right after an edit, drains to 0 as idle
 * approaches the focus session threshold. Not a psychological measurement.
 */
export function computeFocusScore(
  hasSession: boolean,
  lastMonoMs: number | null,
  nowMonoMs: number,
  idleThresholdMs: number = FOCUS_IDLE_THRESHOLD_MS,
): number {
  if (!hasSession || lastMonoMs == null || idleThresholdMs <= 0) {
    return 0;
  }
  const elapsed = nowMonoMs - lastMonoMs;
  if (!Number.isFinite(elapsed) || elapsed < 0) {
    return 0;
  }
  if (elapsed >= idleThresholdMs) {
    return 0;
  }
  return Math.round(100 * (1 - elapsed / idleThresholdMs));
}
