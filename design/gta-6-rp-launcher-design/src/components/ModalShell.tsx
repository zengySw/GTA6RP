import { createContext, useContext, useEffect, useId, useRef, type ReactNode } from "react";
import { X } from "lucide-react";
import { SNAP } from "../snapshot";
import { TONE_HEX, alpha, type Tone } from "../tokens";
import { cn } from "../utils/cn";

/* Modal primitives. Scrim is a flat night tint (no backdrop blur) so Slint can match it.
   Focus: moves to the element marked data-autofocus (else the last action), Tab is
   trapped inside, Esc closes, focus returns to the trigger on close. */

const TitleId = createContext<string | undefined>(undefined);
const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

export function ModalShell({ children, onClose, width = 480, flush, closeButton = true }: { children: ReactNode; onClose: () => void; width?: number; flush?: boolean; closeButton?: boolean }) {
  const panel = useRef<HTMLDivElement>(null);
  const titleId = useId();

  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    const root = panel.current;
    if (!SNAP.still && root) {
      const target = root.querySelector<HTMLElement>("[data-autofocus]") ?? [...root.querySelectorAll<HTMLElement>("[data-actions] button:not([disabled])")].pop();
      target?.focus({ preventScroll: true });
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") return onClose();
      if (e.key !== "Tab" || !root) return;
      const items = [...root.querySelectorAll<HTMLElement>(FOCUSABLE)];
      if (!items.length) return;
      const first = items[0];
      const last = items[items.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      prev?.focus?.({ preventScroll: true });
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="absolute inset-0 z-50 flex items-center justify-center p-8" role="dialog" aria-modal="true" aria-labelledby={titleId}>
      <div className="absolute inset-0 animate-fade-in bg-night-950/80" onClick={onClose} />
      <div
        ref={panel}
        className={cn("relative flex max-h-full w-full animate-pop flex-col overflow-hidden rounded-modal border border-line-strong bg-night-850 shadow-[0_40px_120px_-20px_rgba(0,0,0,.95)]", !flush && "p-7")}
        style={{ maxWidth: width }}
      >
        <TitleId.Provider value={titleId}>{children}</TitleId.Provider>
        {closeButton && !flush && (
          <button aria-label="Закрыть окно" onClick={onClose} className="absolute top-4 right-4 flex h-8 w-8 items-center justify-center rounded-thumb text-mute transition-colors hover:bg-white/[.07] hover:text-fg">
            <X size={17} />
          </button>
        )}
      </div>
    </div>
  );
}

/** Title for flush modals (article) that lay out their own header. */
export function ModalTitle({ children, className }: { children: ReactNode; className?: string }) {
  const id = useContext(TitleId);
  return (
    <h1 id={id} className={className}>
      {children}
    </h1>
  );
}

export function ModalHead({ icon, tone, title, text }: { icon: ReactNode; tone: Tone; title: string; text?: ReactNode }) {
  const c = TONE_HEX[tone];
  const id = useContext(TitleId);
  return (
    <div>
      <span className="flex h-12 w-12 items-center justify-center rounded-ctl-lg" style={{ background: alpha(c, 0.13), color: c }}>
        {icon}
      </span>
      <h2 id={id} className="mt-5 pr-8 text-h2 font-semibold">
        {title}
      </h2>
      {text && <div className="mt-2 text-body leading-relaxed text-mute">{text}</div>}
    </div>
  );
}

export function ModalActions({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div data-actions className={cn("mt-7 flex items-center justify-end gap-2.5", className)}>
      {children}
    </div>
  );
}
