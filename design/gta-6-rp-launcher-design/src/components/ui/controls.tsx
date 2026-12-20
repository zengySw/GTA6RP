import { useRef, useState, type InputHTMLAttributes, type ReactNode, type TextareaHTMLAttributes } from "react";
import { Check, ChevronDown } from "lucide-react";
import { cn } from "../../utils/cn";
import { popItem, popPanel, useDismiss } from "./popover";

/** Toggle visual. Interactive only through its row (the whole row is the hit area) or
    standalone via `onChange`. Knob is warm white in both states. */
export function Toggle({ checked, onChange, label }: { checked: boolean; onChange?: (v: boolean) => void; label?: string }) {
  const track = (
    <span className={cn("relative block h-6 w-10 shrink-0 rounded-full border transition-colors duration-200", checked ? "border-coral bg-coral" : "border-line-strong bg-night-700")} aria-hidden={!onChange}>
      <span className={cn("absolute top-[2px] left-[2px] h-[18px] w-[18px] rounded-full transition-transform duration-200 ease-out-quint", checked ? "translate-x-4 bg-fg" : "bg-fg-2")} />
    </span>
  );
  if (!onChange) return track;
  return (
    <button type="button" role="switch" aria-checked={checked} aria-label={label} onClick={() => onChange(!checked)} className="flex min-h-8 items-center">
      {track}
    </button>
  );
}

/** Segmented control: the one filter control used everywhere. Items are 32px tall. */
export function Segmented<T extends string>({ value, options, onChange, label }: { value: T; options: { value: T; label: ReactNode }[]; onChange: (v: T) => void; label?: string }) {
  return (
    <div className="inline-flex h-10 shrink-0 items-center rounded-ctl border border-line bg-night-850 p-1" role="group" aria-label={label}>
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          onClick={() => onChange(o.value)}
          aria-pressed={value === o.value}
          className={cn("h-8 rounded-inner px-3.5 text-small font-medium whitespace-nowrap transition-colors", value === o.value ? "bg-night-600 text-fg" : "text-mute hover:text-fg")}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Select({ value, options, onChange, width = 220 }: { value: string; options: { value: string; label: string; hint?: string }[]; onChange: (v: string) => void; width?: number }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useDismiss(ref, open, () => setOpen(false));
  const current = options.find((o) => o.value === value);
  return (
    <div ref={ref} className="relative shrink-0" style={{ width }}>
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        className={cn("flex h-10 w-full items-center justify-between rounded-ctl border bg-night-700 px-3.5 text-body transition-colors hover:bg-night-600", open ? "border-coral/60" : "border-line-strong")}
      >
        <span className="truncate">{current?.label}</span>
        <ChevronDown size={16} className={cn("text-mute transition-transform", open && "rotate-180")} />
      </button>
      {open && (
        <div className={cn(popPanel, "absolute top-full right-0 left-0 mt-2")}>
          {options.map((o) => (
            <button
              key={o.value}
              type="button"
              className={cn(popItem, o.value === value && "text-fg")}
              onClick={() => {
                onChange(o.value);
                setOpen(false);
              }}
            >
              <span className="flex-1 truncate">{o.label}</span>
              {o.hint && <span className="text-cap text-mute">{o.hint}</span>}
              {o.value === value && <Check size={15} className="text-coral" />}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

type FieldProps = { label?: string; icon?: ReactNode; hint?: ReactNode; error?: ReactNode; right?: ReactNode };

export function TextField({ label, icon, hint, error, right, className, ...rest }: InputHTMLAttributes<HTMLInputElement> & FieldProps) {
  return (
    <label className={cn("block", className)}>
      {label && <span className="mb-2 block text-small font-medium text-fg-2">{label}</span>}
      <span className={cn("flex h-12 items-center gap-3 rounded-ctl border bg-night-850 px-4 transition-colors focus-within:border-coral/70", error ? "border-bad/60" : "border-line-strong", rest.disabled && "opacity-60")}>
        {icon && <span className="shrink-0 text-dim">{icon}</span>}
        <input {...rest} className="selectable h-full min-w-0 flex-1 bg-transparent text-ui text-fg outline-none placeholder:text-dim" />
        {right}
      </span>
      {(error || hint) && <span className={cn("mt-1.5 block text-small", error ? "text-bad" : "text-mute")}>{error ?? hint}</span>}
    </label>
  );
}

export function TextArea({ label, hint, className, ...rest }: TextareaHTMLAttributes<HTMLTextAreaElement> & { label?: string; hint?: ReactNode }) {
  return (
    <label className={cn("block", className)}>
      {label && <span className="mb-2 block text-small font-medium text-fg-2">{label}</span>}
      <textarea {...rest} className="selectable block w-full resize-none rounded-ctl border border-line-strong bg-night-850 px-4 py-3 text-body leading-relaxed text-fg outline-none placeholder:text-dim focus:border-coral/70" />
      {hint && <span className="mt-1.5 block text-small text-mute">{hint}</span>}
    </label>
  );
}

export function Checkbox({ checked, onChange, children, error }: { checked: boolean; onChange: (v: boolean) => void; children: ReactNode; error?: boolean }) {
  return (
    <button type="button" role="checkbox" aria-checked={checked} onClick={() => onChange(!checked)} className="flex min-h-8 items-start gap-3 py-1 text-left text-small text-fg-2">
      <span className={cn("mt-px flex h-5 w-5 shrink-0 items-center justify-center rounded-chip border transition-colors", checked ? "border-coral bg-coral text-on-glow" : error ? "border-bad/70 bg-night-850" : "border-line-strong bg-night-850")}>
        {checked && <Check size={14} strokeWidth={3} />}
      </span>
      <span>{children}</span>
    </button>
  );
}

/** Six one-digit cells for a one-time code. Digits in JetBrains Mono. */
export function CodeCells({ value, error }: { value: string; error?: boolean }) {
  return (
    <div className="flex gap-2.5" role="group" aria-label="Код из приложения">
      {Array.from({ length: 6 }, (_, i) => {
        const ch = value[i] ?? "";
        const active = i === value.length;
        return (
          <span
            key={i}
            className={cn(
              "flex h-14 w-12 items-center justify-center rounded-ctl border bg-night-850 font-mono text-h2 font-medium",
              error ? "border-bad/60 text-bad" : active ? "border-coral/70" : ch ? "border-line-strong" : "border-line",
              i === 3 && "ml-3",
            )}
          >
            {ch || (active ? <span className="h-6 w-px bg-coral" /> : null)}
          </span>
        );
      })}
    </div>
  );
}
