import { describe, expect, it } from "vitest";
import {
  allocateDurationByLocalDay,
  closeOpenSession,
  FOCUS_IDLE_THRESHOLD_MS,
  noteContentChange,
  unicodeCharCount,
} from "./writingFocusSession";

const BASE = {
  activityKind: "chapter" as const,
  projectId: "p1",
  entityId: "c1",
};

describe("writingFocusSession", () => {
  it("does not create a session when content is unchanged", () => {
    const result = noteContentChange(null, {
      ...BASE,
      previousContent: "hello",
      content: "hello",
      monoMs: 1_000,
      wallMs: 1_000_000,
    });
    expect(result.session).toBeNull();
    expect(result.closed).toEqual([]);
  });

  it("creates a session on first body change and accumulates gaps under idle", () => {
    const first = noteContentChange(null, {
      ...BASE,
      previousContent: "",
      content: "a",
      monoMs: 0,
      wallMs: 1_700_000_000_000,
    });
    expect(first.session).not.toBeNull();
    expect(first.closed).toEqual([]);

    const second = noteContentChange(first.session, {
      ...BASE,
      previousContent: "a",
      content: "ab",
      monoMs: 30_000,
      wallMs: 1_700_000_030_000,
    });
    expect(second.closed).toEqual([]);
    expect(second.session?.intervals).toHaveLength(1);
    expect(second.session?.intervals[0]?.durationMs).toBe(30_000);

    const closed = closeOpenSession(
      second.session!,
      second.session!.lastWallMs,
      "completed",
    );
    expect(closed).toHaveLength(1);
    expect(closed[0]?.active_seconds).toBe(30);
    expect(closed[0]?.added_chars).toBe(2);
    expect(closed[0]?.activity_kind).toBe("chapter");
  });

  it("splits into a new session when gap exceeds 120 seconds", () => {
    const first = noteContentChange(null, {
      ...BASE,
      previousContent: "x",
      content: "xy",
      monoMs: 0,
      wallMs: 1_700_000_000_000,
    });
    const split = noteContentChange(first.session, {
      ...BASE,
      previousContent: "xy",
      content: "xyz",
      monoMs: FOCUS_IDLE_THRESHOLD_MS + 1,
      wallMs: 1_700_000_000_000 + FOCUS_IDLE_THRESHOLD_MS + 1,
    });
    expect(split.closed).toHaveLength(1);
    expect(split.closed[0]?.status).toBe("completed");
    expect(split.session?.lastContent).toBe("xyz");
    expect(split.session?.intervals).toHaveLength(0);
  });

  it("does not split when gap is exactly at the idle threshold", () => {
    const first = noteContentChange(null, {
      ...BASE,
      previousContent: "",
      content: "a",
      monoMs: 0,
      wallMs: 1_700_000_000_000,
    });
    const cont = noteContentChange(first.session, {
      ...BASE,
      previousContent: "a",
      content: "ab",
      monoMs: FOCUS_IDLE_THRESHOLD_MS,
      wallMs: 1_700_000_000_000 + FOCUS_IDLE_THRESHOLD_MS,
    });
    expect(cont.closed).toEqual([]);
    expect(cont.session?.intervals).toHaveLength(1);
    expect(cont.session?.intervals[0]?.durationMs).toBe(FOCUS_IDLE_THRESHOLD_MS);
  });

  it("counts unicode characters for deltas", () => {
    expect(unicodeCharCount("你好")).toBe(2);
    const first = noteContentChange(null, {
      ...BASE,
      previousContent: "你",
      content: "你好",
      monoMs: 0,
      wallMs: 1_700_000_000_000,
    });
    const chars = [...first.session!.charsByDay.values()][0];
    expect(chars).toEqual({ added: 1, removed: 0 });
  });

  it("allocates duration across local midnight without inventing time", () => {
    const beforeMidnight = new Date(2026, 2, 18, 23, 59, 50, 0).getTime();
    const parts = allocateDurationByLocalDay(beforeMidnight, 20_000);
    expect(parts.get("2026-03-18")).toBe(10_000);
    expect(parts.get("2026-03-19")).toBe(10_000);
    let sum = 0;
    for (const ms of parts.values()) {
      sum += ms;
    }
    expect(sum).toBe(20_000);
  });

  it("rejects negative active time from backwards mono by closing without gap", () => {
    const first = noteContentChange(null, {
      ...BASE,
      previousContent: "",
      content: "a",
      monoMs: 50_000,
      wallMs: 1_700_000_050_000,
    });
    const weird = noteContentChange(first.session, {
      ...BASE,
      previousContent: "a",
      content: "ab",
      monoMs: 10_000,
      wallMs: 1_700_000_060_000,
    });
    expect(weird.closed.length).toBeGreaterThanOrEqual(1);
    expect(weird.closed.every((s) => s.active_seconds >= 0)).toBe(true);
    expect(weird.session?.intervals).toHaveLength(0);
  });

  it("treats knowledge and agent as distinct targets from chapter", () => {
    const chapter = noteContentChange(null, {
      ...BASE,
      previousContent: "",
      content: "a",
      monoMs: 0,
      wallMs: 1_700_000_000_000,
    });
    const knowledge = noteContentChange(chapter.session, {
      activityKind: "knowledge",
      projectId: "p1",
      entityId: "e1",
      previousContent: "",
      content: "name",
      monoMs: 5_000,
      wallMs: 1_700_000_005_000,
    });
    expect(knowledge.closed).toHaveLength(1);
    expect(knowledge.closed[0]?.activity_kind).toBe("chapter");
    expect(knowledge.session?.activityKind).toBe("knowledge");

    const agent = noteContentChange(knowledge.session, {
      activityKind: "agent",
      projectId: null,
      entityId: "s1",
      previousContent: "",
      content: "hello",
      monoMs: 10_000,
      wallMs: 1_700_000_010_000,
    });
    expect(agent.closed[0]?.activity_kind).toBe("knowledge");
    expect(agent.session?.activityKind).toBe("agent");
    expect(agent.session?.projectId).toBeNull();
  });
});
