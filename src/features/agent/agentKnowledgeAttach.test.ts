import { beforeEach, describe, expect, it } from "vitest";
import {
  clearAllKnowledgeAttaches,
  getKnowledgeAttaches,
  MAX_AGENT_KNOWLEDGE_ATTACHES,
  resolveFocusedEntriesForSubmit,
  tryAttachKnowledgeEntry,
} from "./agentKnowledgeAttach";

describe("agentKnowledgeAttach", () => {
  beforeEach(() => {
    clearAllKnowledgeAttaches();
  });

  it("attaches up to max then rejects", () => {
    for (let i = 0; i < MAX_AGENT_KNOWLEDGE_ATTACHES; i += 1) {
      expect(
        tryAttachKnowledgeEntry("s1", {
          projectId: "p1",
          entryId: `e${i}`,
          title: `Entry ${i}`,
        }).ok,
      ).toBe(true);
    }
    const overflow = tryAttachKnowledgeEntry("s1", {
      projectId: "p1",
      entryId: "extra",
      title: "Extra",
    });
    expect(overflow.ok).toBe(false);
    expect(getKnowledgeAttaches("s1")).toHaveLength(3);
  });

  it("defaults to the open knowledge entry when no chips are attached", () => {
    const current = {
      projectId: "p1",
      entryId: "e-open",
      title: "Open",
    };
    expect(resolveFocusedEntriesForSubmit([], current)).toEqual([current]);
    expect(resolveFocusedEntriesForSubmit([], null)).toEqual([]);
    expect(
      resolveFocusedEntriesForSubmit(
        [{ projectId: "p1", entryId: "e1", title: "Pinned" }],
        current,
      ),
    ).toEqual([{ projectId: "p1", entryId: "e1", title: "Pinned" }]);
  });
});
