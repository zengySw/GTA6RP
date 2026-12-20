import { ArrowRight, CircleAlert, CircleCheck, Info, TriangleAlert, X } from "lucide-react";
import { useLauncher } from "../state";
import { TOAST_MS, isPersistent } from "../store/toasts";
import { TONE_HEX, alpha, type Tone } from "../tokens";
import type { ToastTone } from "../types";

const TONE: Record<ToastTone, { tone: Tone; icon: typeof Info }> = {
  info: { tone: "info", icon: Info },
  success: { tone: "ok", icon: CircleCheck },
  warn: { tone: "warn", icon: TriangleAlert },
  error: { tone: "bad", icon: CircleAlert },
};

/* Toasts stack above the dock, right-aligned to the gutter. Hover or focus holds the
   timer; warnings and errors with an action stay until closed (role="alert"). */
export function Toasts() {
  const { toasts, dismiss, holdToast } = useLauncher();
  return (
    <div className="pointer-events-none absolute right-[var(--gutter)] bottom-[calc(var(--dock-h)+16px)] z-[60] flex w-[392px] max-w-[calc(100%-48px)] flex-col gap-2.5">
      {toasts.map((t) => {
        const meta = TONE[t.tone];
        const c = TONE_HEX[meta.tone];
        const Icon = meta.icon;
        const sticky = isPersistent(t);
        return (
          <div
            key={t.id}
            role={sticky ? "alert" : "status"}
            onMouseEnter={() => holdToast(t, true)}
            onMouseLeave={() => holdToast(t, false)}
            onFocus={() => holdToast(t, true)}
            onBlur={() => holdToast(t, false)}
            className="group pointer-events-auto relative animate-toast overflow-hidden rounded-card border border-line-strong bg-night-800 shadow-[0_24px_60px_-16px_rgba(0,0,0,.9)]"
          >
            <div className="flex items-start gap-3.5 p-4 pr-12">
              <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-thumb" style={{ background: alpha(c, 0.13), color: c }}>
                <Icon size={18} strokeWidth={2} />
              </span>
              <div className="min-w-0 flex-1 pt-px">
                <div className="text-body leading-snug font-semibold">{t.title}</div>
                {t.text && <div className="mt-0.5 text-small leading-snug text-mute">{t.text}</div>}
                {t.action && (
                  <button
                    onClick={() => {
                      t.action?.run();
                      dismiss(t.id);
                    }}
                    className="mt-3 flex h-8 items-center gap-1.5 rounded-thumb border border-line-strong bg-night-700 px-3 text-small font-medium transition-colors hover:bg-night-600"
                  >
                    {t.action.label} <ArrowRight size={14} />
                  </button>
                )}
              </div>
            </div>
            <button aria-label="Закрыть уведомление" onClick={() => dismiss(t.id)} className="absolute top-2.5 right-2.5 flex h-8 w-8 items-center justify-center rounded-thumb text-mute transition-colors hover:bg-white/[.07] hover:text-fg">
              <X size={15} />
            </button>
            {!sticky && <span className="absolute inset-x-0 bottom-0 h-[2px] origin-left opacity-70 group-hover:[animation-play-state:paused]" style={{ background: c, animation: `toast-life ${TOAST_MS}ms linear forwards` }} />}
          </div>
        );
      })}
    </div>
  );
}
