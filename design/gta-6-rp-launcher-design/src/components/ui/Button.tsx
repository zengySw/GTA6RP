import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn";

/* Buttons.
   primary   afterglow gradient, dark text. Forward actions only (install, play, retry,
             restore, submit) and at most one gradient surface per view.
   secondary night-700 fill + hairline. The default.
   glass     over photographs (solid translucent, no blur).
   ghost     text only. Cancel/stop/back.
   danger    destructive or exit (delete, sign out, close app). Never D-shaped.
   shape="d" the DreamRP D-shape: square-ish left, half-height round right. Primary only.
   Per-corner radii are explicit (right radius = height / 2) so Slint renders the same. */
type BtnVariant = "primary" | "secondary" | "glass" | "ghost" | "danger";
type BtnSize = "sm" | "md" | "lg" | "xl";

interface BtnProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: BtnVariant;
  size?: BtnSize;
  shape?: "default" | "d";
  icon?: ReactNode;
  iconRight?: ReactNode;
}

const variants: Record<BtnVariant, string> = {
  primary: "bg-afterglow hover:bg-afterglow-hi text-on-glow font-semibold shadow-[0_10px_30px_-12px_rgba(255,106,89,.75)]",
  secondary: "bg-night-700 text-fg font-medium border border-line-strong hover:bg-night-600 active:bg-night-700",
  glass: "bg-night-950/70 text-fg font-medium border border-white/15 hover:bg-night-950/85 hover:border-white/25",
  ghost: "text-fg-2 font-medium hover:text-fg hover:bg-white/[.06] active:bg-white/[.03]",
  danger: "bg-bad/10 text-bad font-medium border border-bad/30 hover:bg-bad/[.16] hover:border-bad/50",
};

const sizes: Record<BtnSize, string> = {
  sm: "h-8 px-3 text-small gap-1.5 rounded-thumb",
  md: "h-10 px-4 text-body gap-2 rounded-ctl",
  lg: "h-12 px-5 text-ui gap-2.5 rounded-ctl",
  xl: "h-14 px-7 text-lead gap-3 rounded-ctl-lg",
};

export const D_SHAPE: Record<BtnSize, string> = {
  sm: "rounded-l-[8px] rounded-r-[16px]",
  md: "rounded-l-[10px] rounded-r-[20px]",
  lg: "rounded-l-[12px] rounded-r-[24px] pr-6",
  xl: "rounded-l-[14px] rounded-r-[28px] pr-8",
};

export const Button = forwardRef<HTMLButtonElement, BtnProps>(function Button({ variant = "secondary", size = "md", shape = "default", icon, iconRight, className, children, ...rest }, ref) {
  const disabledPrimary = variant === "primary" && rest.disabled;
  return (
    <button
      ref={ref}
      {...rest}
      className={cn(
        "inline-flex shrink-0 items-center justify-center whitespace-nowrap transition-[background,border-color,color,transform] duration-150 active:scale-[.985] disabled:pointer-events-none",
        disabledPrimary ? "border border-line bg-night-700 font-semibold text-disabled" : cn(variants[variant], "disabled:opacity-45"),
        sizes[size],
        shape === "d" && D_SHAPE[size],
        className,
      )}
    >
      {icon}
      {children}
      {iconRight}
    </button>
  );
});

/** Primary label in the brand voice: Unbounded caps. */
export function CapsLabel({ children }: { children: ReactNode }) {
  return <span className="font-display text-ui leading-none tracking-[.02em] uppercase">{children}</span>;
}

type IconSize = 32 | 36 | 40 | 48;
export function IconButton({ label, size = 40, variant = "secondary", className, children, ...rest }: Omit<ButtonHTMLAttributes<HTMLButtonElement>, "aria-label"> & { label: string; size?: IconSize; variant?: "secondary" | "ghost" | "glass" }) {
  return (
    <button
      {...rest}
      aria-label={label}
      title={label}
      style={{ width: size, height: size }}
      className={cn(
        "inline-flex shrink-0 items-center justify-center transition-colors duration-150 disabled:pointer-events-none disabled:opacity-40",
        size === 48 ? "rounded-ctl-lg" : size === 32 ? "rounded-thumb" : "rounded-ctl",
        variant === "secondary" && "border border-line-strong bg-night-700 text-fg-2 hover:bg-night-600 hover:text-fg",
        variant === "ghost" && "text-mute hover:bg-white/[.06] hover:text-fg",
        variant === "glass" && "border border-white/15 bg-night-950/78 text-fg hover:bg-night-950",
        className,
      )}
    >
      {children}
    </button>
  );
}

/** Inline text link with a 32px hit area (padding, not a bigger font). */
export function TextLink({ children, onClick, className, icon, tone = "fg" }: { children: ReactNode; onClick?: () => void; className?: string; icon?: ReactNode; tone?: "fg" | "coral" | "mute" }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        "-mx-2 inline-flex min-h-8 items-center gap-1.5 rounded-inner px-2 text-small font-medium transition-colors hover:bg-white/[.05]",
        tone === "coral" ? "text-coral hover:text-amber" : tone === "mute" ? "text-mute hover:text-fg" : "text-fg-2 hover:text-fg",
        className,
      )}
    >
      {children}
      {icon}
    </button>
  );
}
