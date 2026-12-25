import { CopyIcon, RotateCwIcon, SaveIcon, TriangleAlertIcon, XIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Document } from "@/components/document";
import { SectionLabel, StatusDot } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { fileName } from "@/lib/api";
import { copyFile, saveFile, type FileItem } from "@/lib/use-files";
import { cn } from "@/lib/utils";

type Props = {
  files: FileItem[];
  onOpen: (file: FileItem) => void;
  onRetry: (file: FileItem) => void;
  onRemove: (file: FileItem) => void;
};
type ItemProps = Omit<Props, "files"> & { file: FileItem };

const nameOf = (file: FileItem) => fileName(file.path) || file.path;
const dotColour = { waiting: "bg-muted-foreground/70", reading: "", done: "", failed: "bg-destructive" };

/** One line for each file, sorted by how far it is. */
export function FileList({ files, ...actions }: Props) {
  const waiting = files.filter((file) => file.status === "waiting").length;
  const group = (title: string, status: FileItem["status"], className?: string) => {
    const group = files.filter((file) => file.status === status);
    if (group.length === 0) return null;
    return (
      <section className="grid grid-cols-[minmax(0,1fr)] gap-3">
        <SectionLabel count={group.length} className={className}>
          {title}
        </SectionLabel>
        <ul aria-label={title} className="grid grid-cols-[minmax(0,1fr)] gap-1.5">
          {group.map((file) => (
            <Row key={file.id} file={file} {...actions} />
          ))}
        </ul>
      </section>
    );
  };
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-6">
      {group("Converting", "reading")}
      {group("Ready", "done")}
      {group("Failed", "failed", "text-destructive")}
      {waiting > 0 && (
        <p className="text-sm text-muted-foreground">{waiting === 1 ? "1 more is waiting" : `${waiting} more are waiting`}</p>
      )}
    </div>
  );
}

function Row({ file, onOpen, onRetry, onRemove }: ItemProps) {
  const name = nameOf(file);
  return (
    <li
      className={cn(
        "relative flex min-h-11 flex-wrap items-center gap-x-3 rounded-[10px] border bg-card py-1.5 pr-2 pl-4 text-sm",
        file.status === "done" && "hover:border-foreground/35",
      )}
    >
      <StatusDot className={dotColour[file.status]} />
      <div className="flex min-w-[min(9rem,100%)] flex-1 flex-wrap items-baseline gap-x-3">
        <Name file={file} name={name} onOpen={onOpen} />
        {file.status === "reading" && <span className="text-[0.8125rem] text-muted-foreground">Reading</span>}
        {file.status === "failed" && <span className="text-[0.8125rem] text-destructive">{file.message}</span>}
      </div>
      {file.status === "reading" && (
        <span className="flex items-center gap-4 pr-2">
          <FileProgress file={file} className="w-45" />
          <span className="min-w-[2.25rem] text-right text-[0.8125rem] font-medium tabular-nums">{percentText(file)}</span>
        </span>
      )}
      <Actions file={file} name={name} onRetry={onRetry}>
        <RemoveButton file={file} name={name} onRemove={onRemove} />
      </Actions>
    </li>
  );
}

/** A preview of each file. */
export function FileTiles({ files, ...actions }: Props) {
  return (
    <ul aria-label="Files" className="grid grid-cols-[repeat(auto-fill,minmax(min(12.5rem,100%),1fr))] gap-4">
      {files.map((file) => (
        <Tile key={file.id} file={file} {...actions} />
      ))}
    </ul>
  );
}

function Tile({ file, onOpen, onRetry, onRemove }: ItemProps) {
  const name = nameOf(file);
  return (
    <li
      className={cn(
        "group/tile relative flex flex-col rounded-xl border bg-card p-2 text-sm",
        file.status === "done" && "hover:border-foreground/35",
      )}
    >
      <div className="relative h-36.5 overflow-hidden rounded-lg bg-muted">
        {file.status === "done" && <Preview text={file.preview ?? ""} />}
        {file.status === "reading" && (
          <div className="grid h-full content-center justify-items-center gap-3">
            <span className="text-xl font-bold tabular-nums">{percentText(file)}</span>
            <FileProgress file={file} className="w-30" />
          </div>
        )}
        {file.status === "failed" && (
          <div className="grid h-full content-center justify-items-center gap-2 overflow-y-auto px-3 py-2 text-center text-[0.8125rem] text-destructive">
            <TriangleAlertIcon aria-hidden className="size-5.5" />
            {file.message}
          </div>
        )}
      </div>
      <div className="flex min-w-0 items-center gap-2 px-1.5 pt-2.5 pb-1">
        <StatusDot className={dotColour[file.status]} />
        <Name file={file} name={name} onOpen={onOpen} />
      </div>
      {file.status === "done" || file.status === "failed" ? (
        <Actions file={file} name={name} onRetry={onRetry} />
      ) : (
        <p className="px-1.5 py-1 text-[0.8125rem] text-muted-foreground">{file.status === "reading" ? "Reading" : "Waiting"}</p>
      )}
      {/* Last, so the keyboard reaches Copy and Save first. */}
      <div className="absolute top-3 right-3 z-10 opacity-0 group-focus-within/tile:opacity-100 group-hover/tile:opacity-100">
        <RemoveButton file={file} name={name} onRemove={onRemove} className="bg-popover hover:bg-accent dark:hover:bg-accent" />
      </div>
    </li>
  );
}

/** The top of the document, on a small sheet of paper. White in both themes, like paper. */
function Preview({ text }: { text: string }) {
  // The last line is often cut off in the middle, which would show as broken formatting.
  const end = text.length >= 600 ? text.lastIndexOf("\n") : -1;
  return (
    <div aria-hidden className="pointer-events-none mx-auto mt-3.5 h-full w-[150px] overflow-hidden rounded-t-[5px] bg-white px-3 pt-2.5">
      <Document
        text={end > 0 ? text.slice(0, end) : text}
        className={cn(
          "text-[8px] leading-[1.55] [&_h1]:text-[11px] [&_h2]:text-[10px] [&_h3]:text-[9px] [&_:is(h1,h2,h3)]:my-1 [&_:is(p,ul,ol,pre,table)]:my-1 [&_:is(p,ul,ol,pre,table)]:text-[8px] [&_:is(pre,code)]:text-[7px]",
          "[&_table]:w-max [&_td]:max-w-20 [&_td]:truncate [&_:is(th,td)]:px-1 [&_:is(th,td)]:py-0.5 [&_div]:overflow-hidden",
        )}
      />
    </div>
  );
}

/** Opens the file. The whole row or tile can be clicked, but only the name is a button. */
function Name({ file, name, onOpen }: { file: FileItem; name: string; onOpen: (file: FileItem) => void }) {
  if (file.status !== "done")
    return (
      <span title={name} className="min-w-0 truncate font-medium">
        {name}
      </span>
    );
  return (
    <button
      type="button"
      title={name}
      onClick={() => onOpen(file)}
      className="min-w-0 cursor-pointer truncate text-left font-medium outline-none after:absolute after:inset-0 after:rounded-[inherit] focus-visible:after:ring-3 focus-visible:after:ring-ring/60"
    >
      {name}
    </button>
  );
}

function Actions({ file, name, onRetry, children }: Pick<ItemProps, "file" | "onRetry"> & { name: string; children?: ReactNode }) {
  if (file.status !== "done" && file.status !== "failed") return null;
  const button = { variant: "ghost", size: "sm", className: "gap-1.5 px-2 [&_svg]:text-muted-foreground" } as const;
  return (
    // Above the button that covers the whole row or tile.
    <div className="relative z-10 ml-auto flex items-center">
      {file.status === "done" ? (
        <>
          <Button {...button} aria-label={`Copy ${name}`} onClick={() => copyFile(file.id)}>
            <CopyIcon /> Copy
          </Button>
          <Button {...button} aria-label={`Save ${name}`} onClick={() => saveFile(file.id)}>
            <SaveIcon /> Save
          </Button>
        </>
      ) : (
        <Button {...button} aria-label={`Try ${name} again`} onClick={() => onRetry(file)}>
          <RotateCwIcon /> Try again
        </Button>
      )}
      {children}
    </div>
  );
}

function RemoveButton({ file, name, onRemove, className }: Pick<ItemProps, "file" | "onRemove"> & { name: string; className?: string }) {
  if (file.status !== "done" && file.status !== "failed") return null;
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={`Remove ${name} from the list`}
      title="Remove from the list"
      className={cn("text-muted-foreground", className)}
      onClick={() => onRemove(file)}
    >
      <XIcon />
    </Button>
  );
}

const percentText = (file: FileItem) => (file.percent === undefined ? "" : `${file.percent}%`);

function FileProgress({ file, className }: { file: FileItem; className?: string }) {
  return <ProgressLine label={`Reading ${nameOf(file)}`} percent={file.percent} className={className} />;
}

/** Slides when nobody knows how far it is. */
export function ProgressLine({ label, percent, className }: { label: string; percent?: number; className?: string }) {
  const unknown = percent === undefined;
  return (
    <Progress
      // A new line once there is a number, so the sliding part does not shrink back to zero.
      key={unknown ? "sliding" : "counting"}
      aria-label={label}
      value={unknown ? null : percent}
      className={cn(
        "**:data-[slot=progress-track]:bg-foreground/18 **:data-[slot=progress-indicator]:rounded-full **:data-[slot=progress-indicator]:bg-status motion-reduce:**:data-[slot=progress-indicator]:transition-none",
        unknown &&
          "**:data-[slot=progress-indicator]:w-1/3 **:data-[slot=progress-indicator]:animate-slide motion-reduce:**:data-[slot=progress-indicator]:w-full motion-reduce:**:data-[slot=progress-indicator]:animate-none motion-reduce:**:data-[slot=progress-indicator]:opacity-40",
        className,
      )}
    />
  );
}
