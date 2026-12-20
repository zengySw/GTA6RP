/* JS mirror of the colour tokens in index.css, for inline styles (SVG, dynamic tints).
   Keep in sync with @theme. The Slint port reads these names 1:1 (see DESIGN.md). */
export const C = {
  night950: "#07080C",
  night900: "#0C0E14",
  night850: "#11141C",
  night800: "#161A24",
  night700: "#1D2230",
  night600: "#282E3F",
  fg: "#F5F1EA",
  fg2: "#CFCAC2",
  mute: "#9A97A1",
  dim: "#85838F",
  disabled: "#6A6874",
  amber: "#FFB35C",
  coral: "#FF7A59",
  rose: "#FF4F7B",
  onGlow: "#1C0C09",
  ok: "#4FDCAE",
  warn: "#F6B444",
  bad: "#FF5468",
  info: "#8FB4FF",
} as const;

export type Tone = "brand" | "ok" | "warn" | "bad" | "info" | "neutral";

/** Solid colour for a tone (brand resolves to coral, the solid stand-in for the gradient). */
export const TONE_HEX: Record<Tone, string> = {
  brand: C.coral,
  ok: C.ok,
  warn: C.warn,
  bad: C.bad,
  info: C.info,
  neutral: C.mute,
};

export const AFTERGLOW = `linear-gradient(100deg, ${C.amber} 0%, ${C.coral} 50%, ${C.rose} 100%)`;

/** Hex colour with alpha (0..1) appended, for tinted chip/tile backgrounds. */
export function alpha(hex: string, a: number): string {
  const v = Math.round(Math.min(1, Math.max(0, a)) * 255)
    .toString(16)
    .padStart(2, "0");
  return `${hex}${v}`;
}

/** Server mood: a coloured sky laid over the photo (linear gradient, top-left → clear). */
export function moodVeil(mood: string): string {
  return `linear-gradient(160deg, ${alpha(mood, 0.42)} 0%, ${alpha(mood, 0.14)} 38%, ${alpha(mood, 0)} 64%)`;
}
