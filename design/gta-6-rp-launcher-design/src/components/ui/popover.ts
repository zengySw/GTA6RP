import { useEffect, type RefObject } from "react";

/* Popover primitives. Panels sit 8px below the top bar and 10px above the dock. */
export function useDismiss(ref: RefObject<HTMLElement | null>, open: boolean, onClose: () => void) {
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) onClose();
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open, onClose, ref]);
}

export const popPanel = "z-40 rounded-card border border-line-strong bg-night-800 p-1.5 shadow-[0_24px_60px_-12px_rgba(0,0,0,.85)] animate-pop";
export const popItem = "flex w-full items-center gap-3 rounded-thumb px-3 h-10 text-left text-body text-fg-2 hover:bg-white/[.06] hover:text-fg transition-colors disabled:pointer-events-none";
export const popLabel = "px-3 pt-2 pb-1.5 text-cap font-medium text-mute";
