import { CopyIcon, EllipsisVerticalIcon, EyeIcon, RotateCwIcon, SaveIcon, TriangleAlertIcon, XIcon } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Spinner } from "@/components/ui/spinner";
import { fileName, fileType } from "@/lib/api";
import { copyFile, saveFile, type FileItem } from "@/lib/use-files";
import { cn } from "@/lib/utils";

/** The colours people know from each program. */
const typeColours: Record<string, string> = {
  pdf: "bg-red-600",
  docx: "bg-blue-600",
  xlsx: "bg-emerald-700",
  xls: "bg-emerald-700",
  csv: "bg-emerald-700",
  pptx: "bg-orange-700",
};

export function FileTypeBadge({ path }: { path: string }) {
  const type = fileType(path);
  if (!type) return null;
  return (
    <span className={cn("shrink-0 rounded px-1.5 text-[11px] leading-5 font-semibold text-white uppercase", typeColours[type] ?? "bg-neutral-600")}>
      {type}
    </span>
  );
}

type Props = { file: FileItem; onOpen: () => void; onRetry: () => void; onRemove: () => void };

export function FileCard({ file, onOpen, onRetry, onRemove }: Props) {
  const name = fileName(file.path) || file.path;
  const done = file.status === "done";
  const failed = file.status === "failed";

  const reading = file.percent === undefined ? "Reading" : `Reading ${file.percent}%`;
  const statusLine = { waiting: "Waiting", reading, done: "Ready", failed: "Failed" }[file.status];

  return (
    <li className="relative">
      <button
        type="button"
        // Stays focusable, so the message of a failed file can be read out.
        aria-disabled={!done}
        onClick={done ? onOpen : undefined}
        className={cn(
          "flex h-full w-full flex-col gap-2 rounded-xl border bg-card p-3 text-left outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50",
          done ? "cursor-pointer hover:border-foreground/40" : "cursor-default",
        )}
      >
        <span
          aria-hidden
          className="grid h-32 w-full place-items-center overflow-hidden rounded-md bg-muted px-5 pt-4 text-muted-foreground"
        >
          {done ? (
            <span className="h-full w-full overflow-hidden rounded-t-sm bg-background p-2 font-mono text-[6px] leading-[1.6] break-words whitespace-pre-wrap text-foreground/70 shadow-sm">
              {file.preview}
            </span>
          ) : failed ? (
            <TriangleAlertIcon className="mb-4 size-6 text-destructive" />
          ) : file.status === "reading" ? (
            <Spinner className="mb-4 size-6 motion-reduce:animate-none" />
          ) : null}
        </span>
        <span className="line-clamp-2 text-sm leading-snug font-medium wrap-anywhere" title={name}>
          {name}
        </span>
        <span className="mt-auto flex flex-wrap items-center gap-x-2 gap-y-1">
          <FileTypeBadge path={file.path} />
          <span className="text-xs leading-5 text-muted-foreground tabular-nums">{statusLine}</span>
        </span>
        {failed && <span className="text-xs text-destructive wrap-anywhere">{file.message}</span>}
      </button>

      {(done || failed) && (
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button
                variant="secondary"
                size="icon-sm"
                aria-label={`More for ${name}`}
                className="absolute top-4 right-4 border-border bg-background"
              />
            }
          >
            <EllipsisVerticalIcon />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-44">
            {done ? (
              <>
                <DropdownMenuItem onClick={onOpen}>
                  <EyeIcon /> Open
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => copyFile(file.id)}>
                  <CopyIcon /> Copy Markdown
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => saveFile(file.id)}>
                  <SaveIcon /> Save as .md
                </DropdownMenuItem>
              </>
            ) : (
              <DropdownMenuItem onClick={onRetry}>
                <RotateCwIcon /> Try again
              </DropdownMenuItem>
            )}
            <DropdownMenuItem onClick={onRemove}>
              <XIcon /> Remove from list
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      )}
    </li>
  );
}
