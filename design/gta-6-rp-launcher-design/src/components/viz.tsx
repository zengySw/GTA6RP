import { C, TONE_HEX, alpha, type Tone } from "../tokens";

export function pingTone(ping: number): Tone {
  return ping === 0 ? "neutral" : ping < 35 ? "ok" : ping < 60 ? "warn" : "bad";
}

/** Four-step signal glyph. Pure rects, trivially portable. */
export function SignalBars({ ping, className }: { ping: number; className?: string }) {
  const level = ping === 0 ? 0 : ping < 30 ? 4 : ping < 40 ? 3 : ping < 60 ? 2 : 1;
  const c = TONE_HEX[pingTone(ping)];
  return (
    <span className={`inline-flex items-end gap-[2px] ${className ?? ""}`} aria-hidden>
      {[4, 7, 10, 13].map((h, i) => (
        <span key={h} className="w-[3px] rounded-[1px]" style={{ height: h, background: i < level ? c : "rgb(255 255 255 / .14)" }} />
      ))}
    </span>
  );
}

/** Capacity: players / max. Turns amber above 90%. */
export function Capacity({ value, off, className }: { value: number; off?: boolean; className?: string }) {
  const c = off ? "rgb(255 255 255 / .12)" : value > 0.9 ? C.warn : C.fg;
  return (
    <div className={`relative h-[3px] overflow-hidden rounded-full bg-white/[.08] ${className ?? ""}`}>
      <div className="absolute inset-y-0 left-0 rounded-full" style={{ width: `${Math.min(100, value * 100)}%`, background: c, opacity: off ? 1 : 0.7 }} />
    </div>
  );
}

/** Speed history: solid coral line over a flat coral wash (no gradients). */
export function Sparkline({ data, height = 44, max = 80, muted }: { data: number[]; height?: number; max?: number; muted?: boolean }) {
  const w = 400;
  const pts = data.map((v, i) => [(i / (data.length - 1)) * w, height - 2 - (Math.min(v, max) / max) * (height - 6)] as const);
  const line = pts.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`).join(" ");
  const c = muted ? C.mute : C.coral;
  return (
    <svg viewBox={`0 0 ${w} ${height}`} preserveAspectRatio="none" className="block w-full" style={{ height }} aria-hidden>
      <path d={`${line} L${w} ${height} L0 ${height} Z`} fill={alpha(c, 0.12)} />
      <path d={line} fill="none" stroke={c} strokeWidth="1.6" vectorEffect="non-scaling-stroke" strokeLinejoin="round" />
    </svg>
  );
}
