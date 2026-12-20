/** Russian plural: plural(4, ["игрок", "игрока", "игроков"]) → "игрока". */
export function plural(n: number, forms: [string, string, string]): string {
  const a = Math.abs(n) % 100;
  const b = a % 10;
  if (a > 10 && a < 20) return forms[2];
  if (b > 1 && b < 5) return forms[1];
  if (b === 1) return forms[0];
  return forms[2];
}

export const players = (n: number) => plural(n, ["игрок", "игрока", "игроков"]);

/** Russian number format with thin no-break spaces: 48 211. */
export const fmtRu = (n: number) => n.toLocaleString("ru-RU").replace(/\u00a0/g, "\u202f");

/** Decimal with a comma, fixed digits: 21,5. */
export const fmtDec = (n: number, digits = 1) => n.toFixed(digits).replace(".", ",");

/** Size in МБ below 1 ГБ, otherwise ГБ with one decimal. */
export const fmtSize = (mb: number) => (mb >= 1024 ? `${fmtDec(mb / 1024)} ГБ` : `${fmtRu(Math.round(mb))} МБ`);

/** Duration as a human estimate, never a clock: «≈ 12 мин», «меньше минуты», «≈ 1 ч 05 мин». */
export function fmtEta(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "—";
  if (seconds < 60) return "меньше минуты";
  const m = Math.round(seconds / 60);
  if (m < 60) return `≈ ${m} мин`;
  return `≈ ${Math.floor(m / 60)} ч ${String(m % 60).padStart(2, "0")} мин`;
}

/** Stopwatch for live counters (session, countdown). Rendered in JetBrains Mono. */
export function fmtClock(s: number): string {
  const h = Math.floor(s / 3600);
  const m = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
  const sec = String(Math.floor(s % 60)).padStart(2, "0");
  return h > 0 ? `${h}:${m}:${sec}` : `${m}:${sec}`;
}
