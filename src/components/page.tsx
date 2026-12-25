import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

/** The space on both sides of every page. */
export const gutter = "px-6 min-[900px]:px-10";

export function PageHeading({ title, live, children, actions, className }: {
  title: string;
  /** Tells screen readers when the line below the title changes. */
  live?: boolean;
  children: ReactNode;
  actions?: ReactNode;
  className?: string;
}) {
  return (
    <header className={cn("flex flex-wrap items-center gap-x-6 gap-y-3 pt-6 pb-5", gutter, className)}>
      <div className="min-w-[min(16rem,100%)] flex-1">
        <h1 className="text-3xl leading-tight font-bold tracking-tight">{title}</h1>
        <p role={live ? "status" : undefined} className="mt-1 text-sm text-muted-foreground">
          {children}
        </p>
      </div>
      {actions && <div className="flex flex-wrap gap-2">{actions}</div>}
    </header>
  );
}

/** The small heading above a list or a panel. */
export function SectionLabel({ count, className, children }: { count?: number; className?: string; children: ReactNode }) {
  return (
    <h2 className={cn("text-xs font-bold tracking-wider text-muted-foreground uppercase", className)}>
      {children}
      {count !== undefined && <span className="ml-2.5 font-medium">{count}</span>}
    </h2>
  );
}

export function StatusDot({ className }: { className?: string }) {
  return <span aria-hidden className={cn("size-2 shrink-0 rounded-full bg-status", className)} />;
}
