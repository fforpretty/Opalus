import { describe, expect, it } from "vitest";
import {
  FOCUS_IDLE_THRESHOLD_STORAGE_KEY,
  readStoredFocusIdleThresholdMs,
  resolveInitialFocusIdleThresholdMs,
  writeStoredFocusIdleThresholdMs,
} from "./focusIdleThresholdStore";

function memoryStorage(
  initial: Record<string, string> = {},
): Storage {
  const map = new Map(Object.entries(initial));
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
    key() {
      return null;
    },
    removeItem(key: string) {
      map.delete(key);
    },
    setItem(key: string, value: string) {
      map.set(key, value);
    },
  };
}

describe("focusIdleThresholdStore", () => {
  it("defaults to 120s when unset", () => {
    expect(resolveInitialFocusIdleThresholdMs(memoryStorage())).toBe(120_000);
  });

  it("round-trips valid presets", () => {
    const storage = memoryStorage();
    writeStoredFocusIdleThresholdMs(300_000, storage);
    expect(storage.getItem(FOCUS_IDLE_THRESHOLD_STORAGE_KEY)).toBe("300000");
    expect(readStoredFocusIdleThresholdMs(storage)).toBe(300_000);
  });

  it("ignores invalid stored values", () => {
    const storage = memoryStorage({
      [FOCUS_IDLE_THRESHOLD_STORAGE_KEY]: "999",
    });
    expect(readStoredFocusIdleThresholdMs(storage)).toBeNull();
    expect(resolveInitialFocusIdleThresholdMs(storage)).toBe(120_000);
  });
});
