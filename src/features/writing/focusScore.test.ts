import { describe, expect, it } from "vitest";
import { computeFocusScore } from "./focusScore";
import { FOCUS_IDLE_THRESHOLD_MS } from "./writingFocusSession";

describe("computeFocusScore", () => {
  it("returns 0 with no session", () => {
    expect(computeFocusScore(false, 0, 0)).toBe(0);
    expect(computeFocusScore(true, null, 1_000)).toBe(0);
  });

  it("returns 100 immediately after an edit", () => {
    expect(computeFocusScore(true, 1_000, 1_000)).toBe(100);
  });

  it("returns about 50 at half the idle window", () => {
    const last = 0;
    const now = FOCUS_IDLE_THRESHOLD_MS / 2;
    expect(computeFocusScore(true, last, now)).toBe(50);
  });

  it("returns 0 at or beyond the idle threshold", () => {
    expect(computeFocusScore(true, 0, FOCUS_IDLE_THRESHOLD_MS)).toBe(0);
    expect(computeFocusScore(true, 0, FOCUS_IDLE_THRESHOLD_MS + 1)).toBe(0);
  });

  it("returns 0 when mono clock goes backwards", () => {
    expect(computeFocusScore(true, 5_000, 1_000)).toBe(0);
  });
});
