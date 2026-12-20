import type { ReactNode } from "react";
import type { Shot } from "../data";
import { moodVeil } from "../tokens";
import { cn } from "../utils/cn";

/* A photograph cropped by its Shot (focus + zoom) with the optional server mood veil.
   Fills its positioned parent. Slint: Image with source-clip computed from focus/zoom,
   plus a Rectangle with the mood linear gradient. */
export function Photo({ shot, className, opacity, mood = true, children }: { shot: Shot; className?: string; opacity?: number; mood?: boolean; children?: ReactNode }) {
  const [fx = "50%", fy = "50%"] = shot.focus.split(" ");
  const zoom = shot.zoom ?? 1;
  return (
    <span className={cn("absolute inset-0 block overflow-hidden", className)} aria-hidden>
      <img
        src={shot.src}
        alt=""
        draggable={false}
        className="absolute inset-0 h-full w-full object-cover"
        style={{ objectPosition: shot.focus, transform: zoom !== 1 ? `scale(${zoom})` : undefined, transformOrigin: `${fx} ${fy}`, opacity }}
      />
      {mood && shot.mood && <span className="absolute inset-0" style={{ background: moodVeil(shot.mood) }} />}
      {children}
    </span>
  );
}

/** Fixed-size photo thumbnail (server list, dock picker, teasers). */
export function Thumb({ shot, width, height, className, dim }: { shot: Shot; width: number; height?: number; className?: string; dim?: boolean }) {
  return (
    <span className={cn("relative block shrink-0 overflow-hidden rounded-thumb bg-night-700", className)} style={{ width, height: height ?? width }}>
      <Photo shot={shot} opacity={dim ? 0.4 : undefined} />
    </span>
  );
}
