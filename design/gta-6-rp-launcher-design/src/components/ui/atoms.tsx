import type { ReactNode } from "react";
import { siDiscord, siTelegram, siVk, siYoutube } from "simple-icons";
import { AFTERGLOW, TONE_HEX, alpha, type Tone } from "../../tokens";
import { cn } from "../../utils/cn";

/* ───────────── Brand glyphs (third-party services only) ───────────── */
const BRANDS = { discord: siDiscord, telegram: siTelegram, youtube: siYoutube, vk: siVk };
export function BrandIcon({ name, size = 18, className }: { name: keyof typeof BRANDS; size?: number; className?: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden>
      <path d={BRANDS[name].path} />
    </svg>
  );
}

/** Status dot. Never the only signal: always next to a word. */
export function Dot({ tone = "ok", size = 8, ring }: { tone?: Tone; size?: number; ring?: boolean }) {
  const c = TONE_HEX[tone];
  return <span className="inline-block shrink-0 rounded-full" style={{ width: size, height: size, background: c, boxShadow: ring ? `0 0 0 3px ${alpha(c, 0.18)}` : undefined }} />;
}

/** Chip. On photographs always the solid night chip (night-950 78%). */
export function Chip({ children, tone = "neutral", onImage, className, icon }: { children: ReactNode; tone?: Tone; onImage?: boolean; className?: string; icon?: ReactNode }) {
  const c = TONE_HEX[tone];
  const style = onImage
    ? { background: "rgb(7 8 12 / .78)", color: tone === "neutral" ? "#CFCAC2" : c }
    : tone === "neutral"
      ? { background: "rgb(255 255 255 / .07)", color: "#CFCAC2" }
      : { background: alpha(c, 0.13), color: c };
  return (
    <span className={cn("inline-flex h-6 shrink-0 items-center gap-1 rounded-chip px-2 text-cap font-medium whitespace-nowrap", className)} style={style}>
      {icon}
      {children}
    </span>
  );
}

/** Icon tile: 36px rounded square, neutral or tinted by a tone. */
export function IconTile({ icon, tone = "neutral", size = 36, className }: { icon: ReactNode; tone?: Tone; size?: 36 | 40 | 48; className?: string }) {
  const c = TONE_HEX[tone];
  return (
    <span
      className={cn("flex shrink-0 items-center justify-center", size === 48 ? "rounded-ctl-lg" : "rounded-thumb", className)}
      style={{ width: size, height: size, ...(tone === "neutral" ? { background: "#1D2230", color: "#CFCAC2" } : { background: alpha(c, 0.13), color: c }) }}
    >
      {icon}
    </span>
  );
}

/** Progress bar. The gradient is reserved for the dock horizon (2px marker); bars in
    cards are solid coral or a functional colour. */
export function Progress({ value, tone = "brand", height = 4, gradient, className, track = "bg-white/[.08]" }: { value: number | "scan"; tone?: Tone; height?: number; gradient?: boolean; className?: string; track?: string }) {
  const fill = gradient ? AFTERGLOW : TONE_HEX[tone];
  return (
    <div className={cn("relative w-full overflow-hidden rounded-full", track, className)} style={{ height }} role="progressbar" aria-valuenow={value === "scan" ? undefined : Math.round(value * 100)}>
      {value === "scan" ? (
        <div className="animate-scan absolute inset-y-0 left-0 w-[28%] rounded-full" style={{ background: fill }} />
      ) : (
        <div className="absolute inset-y-0 left-0 rounded-full transition-[width] duration-300 ease-out" style={{ width: `${Math.min(100, Math.max(0, value * 100))}%`, background: fill }} />
      )}
    </div>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return <div className={cn("animate-breathe rounded-thumb bg-night-700", className)} />;
}

/** Inline notice: an icon and a sentence, no box. For statuses that are not actions. */
export function Notice({ icon, tone = "warn", children, className }: { icon: ReactNode; tone?: Tone; children: ReactNode; className?: string }) {
  return (
    <div className={cn("flex items-start gap-2.5 text-small", className)} style={{ color: TONE_HEX[tone] }}>
      <span className="mt-px shrink-0">{icon}</span>
      <span className="min-w-0">{children}</span>
    </div>
  );
}

/** Callout: tinted block for an inline error/warning inside a form or card. */
export function Callout({ icon, tone = "warn", title, children, action, className }: { icon: ReactNode; tone?: Tone; title: ReactNode; children?: ReactNode; action?: ReactNode; className?: string }) {
  const c = TONE_HEX[tone];
  return (
    <div className={cn("flex items-start gap-3 rounded-ctl border px-4 py-3.5", className)} style={{ borderColor: alpha(c, 0.3), background: alpha(c, 0.07) }} role={tone === "bad" ? "alert" : "status"}>
      <span className="mt-px shrink-0" style={{ color: c }}>
        {icon}
      </span>
      <div className="min-w-0 flex-1">
        <div className="text-body font-medium text-fg">{title}</div>
        {children && <div className="mt-0.5 text-small text-fg-2">{children}</div>}
      </div>
      {action && <div className="shrink-0 self-center">{action}</div>}
    </div>
  );
}
