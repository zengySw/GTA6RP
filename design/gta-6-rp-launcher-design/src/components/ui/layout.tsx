import type { ReactNode } from "react";
import { cn } from "../../utils/cn";

export const card = "rounded-card border border-line bg-night-850";

export function PageHeader({ title, sub, children, className }: { title: string; sub?: ReactNode; children?: ReactNode; className?: string }) {
  return (
    <div className={cn("flex flex-wrap items-end justify-between gap-x-8 gap-y-4", className)}>
      <div className="min-w-0">
        <h1 className="font-display text-h1 font-semibold">{title}</h1>
        {sub && <div className="mt-2.5 text-body text-mute">{sub}</div>}
      </div>
      {children && <div className="flex flex-wrap items-center gap-2.5">{children}</div>}
    </div>
  );
}

export function SectionTitle({ children, action, className }: { children: ReactNode; action?: ReactNode; className?: string }) {
  return (
    <div className={cn("flex min-h-8 items-center justify-between gap-4", className)}>
      <h2 className="text-h3 font-semibold">{children}</h2>
      {action}
    </div>
  );
}

/** Small group label above a card on system pages. */
export function GroupLabel({ children, action, className }: { children: ReactNode; action?: ReactNode; className?: string }) {
  return (
    <div className={cn("mb-3 flex min-h-8 items-end justify-between gap-4", className)}>
      <h2 className="text-small font-medium text-mute">{children}</h2>
      {action}
    </div>
  );
}
