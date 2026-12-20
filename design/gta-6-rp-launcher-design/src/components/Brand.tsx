import { useId } from "react";
import { C } from "../tokens";
import { cn } from "../utils/cn";

/* DreamRP mark: a "D" that is also a sun meeting the horizon.
   Above the horizon cut (y = 19): full afterglow. Below (y = 21): the reflection at half
   strength. Plain path + linear gradient + clip rects, exportable as SVG for Slint.
   Minimum size 28px, below that the cut stops reading. */
const D_PATH = "M8 5h7a11 11 0 0 1 0 22H8a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z";

export function Mark({ size = 28, className }: { size?: number; className?: string }) {
  const id = useId();
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" className={className} aria-hidden>
      <defs>
        <linearGradient id={`${id}g`} x1="0" y1="5" x2="0" y2="27" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor={C.amber} />
          <stop offset=".55" stopColor={C.coral} />
          <stop offset="1" stopColor={C.rose} />
        </linearGradient>
        <clipPath id={`${id}t`}>
          <rect x="0" y="0" width="32" height="19" />
        </clipPath>
        <clipPath id={`${id}b`}>
          <rect x="0" y="21" width="32" height="11" />
        </clipPath>
      </defs>
      <path d={D_PATH} fill={`url(#${id}g)`} clipPath={`url(#${id}t)`} />
      <path d={D_PATH} fill={`url(#${id}g)`} opacity=".5" clipPath={`url(#${id}b)`} />
    </svg>
  );
}

export function Wordmark({ size = 17, className }: { size?: number; className?: string }) {
  return (
    <span className={cn("font-display leading-none font-semibold tracking-[-.02em] whitespace-nowrap", className)} style={{ fontSize: size }}>
      Dream<span className="text-coral">RP</span>
    </span>
  );
}

/** Top-bar lockup: 28px mark, 17px wordmark nudged 1px down to sit on the nav baseline. */
export function Logo({ size = 17, className }: { size?: number; className?: string }) {
  return (
    <span className={cn("inline-flex items-center gap-2", className)}>
      <Mark size={Math.max(28, Math.round(size * 1.65))} />
      <Wordmark size={size} className="translate-y-px" />
    </span>
  );
}
