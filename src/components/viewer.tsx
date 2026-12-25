import { ArrowLeftIcon, CopyIcon, SaveIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Document } from "@/components/document";
import { gutter } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Spinner } from "@/components/ui/spinner";
import { api, fileName, fileType } from "@/lib/api";
import { hideUser } from "@/lib/private";
import { copyFile, saveFile, type FileItem } from "@/lib/use-files";
import { cn } from "@/lib/utils";

/** Showing more than this makes the window slow. Copy and Save always use everything. */
const LIMIT = { formatted: 60_000, markdown: 200_000 };

type Mode = keyof typeof LIMIT;

const modes: { id: Mode; name: string }[] = [
  { id: "formatted", name: "Formatted" },
  { id: "markdown", name: "Markdown" },
];

/** Cut at the end of a line, so a table or heading is not broken in the middle. */
function start(text: string, limit: number) {
  if (text.length <= limit) return text;
  const end = text.lastIndexOf("\n", limit);
  return text.slice(0, end > limit / 2 ? end : limit);
}

export function Viewer({ file, onClose }: { file: FileItem; onClose: () => void }) {
  const [text, setText] = useState<string>();
  const [problem, setProblem] = useState<string>();
  const [mode, setMode] = useState<Mode>("formatted");
  const heading = useRef<HTMLHeadingElement>(null);
  const name = fileName(file.path);

  useEffect(() => {
    // Tells screen readers which file is open.
    heading.current?.focus();
    api.getText(file.id).then(setText, (error) => setProblem(String(error)));
  }, [file.id]);

  const shown = text === undefined ? "" : start(text, LIMIT[mode]);

  return (
    <div className="flex h-full flex-col">
      <header className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b px-4 py-3">
        <div className="flex min-w-40 flex-1 items-center gap-2">
          <Button variant="ghost" size="icon" aria-label="Back to files" title="Back to files" onClick={onClose}>
            <ArrowLeftIcon />
          </Button>
          <h1 ref={heading} tabIndex={-1} title={hideUser(file.path)} className="truncate font-medium outline-none">
            {name}
          </h1>
          <FileTypeBadge path={file.path} />
        </div>
        <div role="group" aria-label="Show as" className="flex rounded-lg bg-muted p-0.75">
          {modes.map(({ id, name }) => (
            <button
              key={id}
              type="button"
              aria-pressed={mode === id}
              onClick={() => setMode(id)}
              className={cn(
                "rounded-md px-2.5 py-0.5 text-sm font-medium text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50",
                mode === id && "bg-background text-foreground shadow-sm",
              )}
            >
              {name}
            </button>
          ))}
        </div>
        <div className="flex gap-2">
          <Button variant="outline" onClick={() => saveFile(file.id)}>
            <SaveIcon /> Save
          </Button>
          <Button onClick={() => copyFile(file.id)}>
            <CopyIcon /> Copy
          </Button>
        </div>
      </header>

      {problem && <p className="p-6 text-destructive">{problem}</p>}
      {text === undefined && !problem && <Spinner className="m-6 text-muted-foreground" />}
      {text !== undefined && (
        <div
          key={mode}
          tabIndex={0}
          role="region"
          aria-label={mode === "formatted" ? "Formatted text" : "Markdown"}
          onKeyDown={selectOnlyThis}
          className={cn(
            "min-h-0 flex-1 overflow-auto py-5 outline-none select-text focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:ring-inset",
            gutter,
          )}
        >
          {mode === "formatted" ? (
            <Document text={shown} className="max-w-3xl dark:prose-invert" />
          ) : (
            <pre className="font-mono text-[13px] leading-relaxed wrap-anywhere whitespace-pre-wrap">{shown}</pre>
          )}
        </div>
      )}
      {text !== undefined && shown.length < text.length && (
        <p className="border-t bg-muted px-6 py-2 text-sm">
          This is a long document, so only the first part is shown. Copy and Save include all of it.
        </p>
      )}
    </div>
  );
}

/** Ctrl+A selects the document and not the buttons around it. */
function selectOnlyThis(event: React.KeyboardEvent<HTMLElement>) {
  if (!event.ctrlKey || event.key.toLowerCase() !== "a") return;
  event.preventDefault();
  window.getSelection()?.selectAllChildren(event.currentTarget);
}

/** The colours people know from each program. */
const typeColours: Record<string, string> = {
  pdf: "bg-red-600",
  docx: "bg-blue-600",
  xlsx: "bg-emerald-700",
  xls: "bg-emerald-700",
  csv: "bg-emerald-700",
  pptx: "bg-orange-700",
};

function FileTypeBadge({ path }: { path: string }) {
  const type = fileType(path);
  if (!type) return null;
  return (
    <span className={cn("shrink-0 rounded px-1.5 text-[11px] leading-5 font-semibold text-white uppercase", typeColours[type] ?? "bg-slate-600")}>
      {type}
    </span>
  );
}
