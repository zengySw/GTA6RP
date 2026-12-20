import { useCallback, useEffect, useRef, useState } from "react";
import { SNAP } from "../snapshot";
import type { Toast } from "../types";
import { sampleToast } from "./toastSamples";

/* Toast queue. Plain toasts auto-dismiss after 5.2 s; the timer pauses while the toast is
   hovered or focused. Warnings and errors that carry an action stay until dismissed. */
export const TOAST_MS = 5200;

export const isPersistent = (t: Omit<Toast, "id">) => !!t.action && (t.tone === "warn" || t.tone === "error");

let nextId = 1;

export function useToasts() {
  const [toasts, setToasts] = useState<Toast[]>(() => (SNAP.toast ? [{ ...sampleToast(SNAP.toast), id: nextId++ }] : []));
  const timers = useRef(new Map<number, number>());

  const dismiss = useCallback((id: number) => {
    window.clearTimeout(timers.current.get(id));
    timers.current.delete(id);
    setToasts((list) => list.filter((x) => x.id !== id));
  }, []);

  const schedule = useCallback(
    (id: number) => {
      if (SNAP.still) return;
      window.clearTimeout(timers.current.get(id));
      timers.current.set(id, window.setTimeout(() => dismiss(id), TOAST_MS));
    },
    [dismiss],
  );

  const notify = useCallback(
    (t: Omit<Toast, "id">) => {
      const id = nextId++;
      setToasts((list) => [...list.slice(-2), { ...t, id }]);
      if (!isPersistent(t)) schedule(id);
    },
    [schedule],
  );

  /** Hover/focus hold: stop the timer while held, restart it in full on release. */
  const hold = useCallback(
    (t: Toast, held: boolean) => {
      if (isPersistent(t)) return;
      if (held) {
        window.clearTimeout(timers.current.get(t.id));
        timers.current.delete(t.id);
      } else schedule(t.id);
    },
    [schedule],
  );

  useEffect(() => {
    const map = timers.current;
    return () => map.forEach((h) => window.clearTimeout(h));
  }, []);

  return { toasts, notify, dismiss, hold };
}
