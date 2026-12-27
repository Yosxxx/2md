import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

/** The Files page before anything was added. */
export function DropScreen({ onChoose }: { onChoose: () => void }) {
  return (
    <div className="grid h-full content-center-safe justify-items-center overflow-y-auto px-6 py-6 text-center">
      <SampleCards />
      <p className="flex items-center gap-2 text-xs font-bold tracking-wider text-muted-foreground uppercase">
        <span aria-hidden className="size-[7px] shrink-0 rounded-full bg-brand" />
        Stays on this computer
      </p>
      <h1 className="mt-3 text-[2.625rem] leading-tight font-bold tracking-[-0.03em] text-balance">Drop your files here.</h1>
      <p className="mt-2 text-[0.9375rem] text-balance text-muted-foreground">
        One file or a whole folder. You get clean Markdown that any AI can read.
      </p>
      <Button size="lg" className="mt-6 px-6" onClick={onChoose}>
        Choose files
      </Button>
      <p className="mt-6 text-[0.8125rem] text-muted-foreground">Also scans, pictures, PowerPoint, Outlook, EPUB, web pages and more</p>
    </div>
  );
}

/** Decoration, and the first thing to go when the window is low. */
function SampleCards() {
  const line = "h-1 rounded-full bg-[#b9c3d8]";
  return (
    <div aria-hidden className="mt-2 mb-10 flex [@media(max-height:560px)]:hidden">
      <SampleCard name="PDF" text="reports, bills" type="PDF" badge="bg-[#c5221f]" className="translate-y-2 -rotate-7">
        <span className={cn(line, "mb-1 h-2 w-10")} />
        <span className={cn(line, "w-full")} />
        <span className={cn(line, "w-11/12")} />
        <span className={cn(line, "w-full")} />
        <span className="mt-0.5 h-4 w-8 rounded-[2px] bg-[#b9c3d8]" />
      </SampleCard>
      <SampleCard name="Word" text="letters, notes" type="DOCX" badge="bg-[#1d5bd6]" className="z-10 mx-1.5">
        <span className={cn(line, "mb-1 h-2 w-13")} />
        <span className={cn(line, "w-full")} />
        <span className={cn(line, "w-11/12")} />
        <span className={cn(line, "w-full")} />
        <span className={cn(line, "w-full")} />
        <span className={cn(line, "w-1/2")} />
      </SampleCard>
      <SampleCard name="Excel" text="tables, lists" type="XLSX" badge="bg-[#0f7a4f]" className="translate-y-2 rotate-7">
        <span className="grid grid-cols-3 gap-1">
          {Array.from({ length: 12 }, (_, cell) => (
            <span key={cell} className={cn("h-2.5 rounded-[2px] bg-[#b9c3d8]", cell > 2 && "opacity-55")} />
          ))}
        </span>
      </SampleCard>
    </div>
  );
}

type SampleProps = { name: string; text: string; type: string; badge: string; className: string; children: ReactNode };

function SampleCard({ name, text, type, badge, className, children }: SampleProps) {
  return (
    <div className={cn("relative w-[136px] rounded-[14px] border bg-popover px-4 pt-5 pb-5 text-left shadow-lg shadow-black/10", className)}>
      {/* Tape */}
      <span className="absolute -top-2 left-1/2 h-4 w-12 -translate-x-1/2 rounded-[2px] bg-muted-foreground/45" />
      <span className={cn("absolute top-3.5 right-1.5 rounded-full px-1.5 text-[11px] leading-[18px] font-bold text-white", badge)}>{type}</span>
      <span className="mx-1 flex h-[84px] flex-col gap-[5px] rounded-[5px] bg-[#eef2fb] p-2.5 dark:bg-[#f4f6fb]">{children}</span>
      <span className="mt-3 block text-base leading-5 font-bold">{name}</span>
      <span className="block text-xs leading-5 font-medium text-muted-foreground">{text}</span>
    </div>
  );
}
