import { describe, expect, it } from "vitest";
import {
  FOCUS_RING_VISIBLE_STORAGE_KEY,
  readStoredFocusRingVisible,
  resolveInitialFocusRingVisible,
  writeStoredFocusRingVisible,
} from "./focusRingVisibleStore";

function memoryStorage(initial: Record<string, string> = {}): Storage {
  const map = new Map<string, string>(Object.entries(initial));
  return {
    get length() {
      return map.size;
    },
    clear() {
      map.clear();
    },
    getItem(key: string) {
      return map.has(key) ? map.get(key)! : null;
    },
    key(index: number) {
      return [...map.keys()][index] ?? null;
    },
    removeItem(key: string) {
      map.delete(key);
    },
    setItem(key: string, value: string) {
      map.set(key, value);
    },
  };
}

describe("focusRingVisibleStore", () => {
  it("defaults to visible", () => {
    expect(resolveInitialFocusRingVisible(memoryStorage())).toBe(true);
  });

  it("persists off/on", () => {
    const storage = memoryStorage();
    writeStoredFocusRingVisible(false, storage);
    expect(storage.getItem(FOCUS_RING_VISIBLE_STORAGE_KEY)).toBe("0");
    expect(readStoredFocusRingVisible(storage)).toBe(false);
    writeStoredFocusRingVisible(true, storage);
    expect(readStoredFocusRingVisible(storage)).toBe(true);
  });
});
