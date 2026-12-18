export const FOCUS_RING_VISIBLE_STORAGE_KEY = "opalus.focusRing.visible";

let focusRingVisible = true;
const listeners = new Set<(visible: boolean) => void>();

export function getFocusRingVisible(): boolean {
  return focusRingVisible;
}

export function setFocusRingVisibleState(visible: boolean): void {
  if (focusRingVisible === visible) {
    return;
  }
  focusRingVisible = visible;
  for (const listener of listeners) {
    listener(visible);
  }
}

export function subscribeFocusRingVisible(
  listener: (visible: boolean) => void,
): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function readStoredFocusRingVisible(
  storage: Pick<Storage, "getItem"> | null = typeof localStorage !== "undefined"
    ? localStorage
    : null,
): boolean | null {
  if (!storage) {
    return null;
  }
  try {
    const raw = storage.getItem(FOCUS_RING_VISIBLE_STORAGE_KEY);
    if (raw === "0" || raw === "false") {
      return false;
    }
    if (raw === "1" || raw === "true") {
      return true;
    }
  } catch {
    // ignore
  }
  return null;
}

export function writeStoredFocusRingVisible(
  visible: boolean,
  storage: Pick<Storage, "setItem"> | null = typeof localStorage !== "undefined"
    ? localStorage
    : null,
): void {
  if (!storage) {
    return;
  }
  try {
    storage.setItem(FOCUS_RING_VISIBLE_STORAGE_KEY, visible ? "1" : "0");
  } catch {
    // ignore
  }
}

export function resolveInitialFocusRingVisible(
  storage: Pick<Storage, "getItem"> | null = typeof localStorage !== "undefined"
    ? localStorage
    : null,
): boolean {
  return readStoredFocusRingVisible(storage) ?? true;
}

export function setAndPersistFocusRingVisible(visible: boolean): void {
  writeStoredFocusRingVisible(visible);
  setFocusRingVisibleState(visible);
}

export function bootstrapFocusRingVisiblePreference(): boolean {
  const visible = resolveInitialFocusRingVisible();
  setFocusRingVisibleState(visible);
  return visible;
}
