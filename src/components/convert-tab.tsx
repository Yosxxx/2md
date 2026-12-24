import { CopyIcon, FileUpIcon, PlusIcon, SaveIcon, TriangleAlertIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button, buttonVariants } from "@/components/ui/button";
import { Spinner } from "@/components/ui/spinner";
import { api, fileName } from "@/lib/api";
import type { useConverter } from "@/lib/use-converter";
import { cn } from "@/lib/utils";

/** Showing more than this makes the window slow. Copy and Save always use everything. */
const PREVIEW_LIMIT = 200_000;

type Props = { converter: ReturnType<typeof useConverter>; dragging: boolean };

export function ConvertTab({ converter, dragging }: Props) {
  const { state, choose, reset } = converter;

  if (state.kind === "working") return <Working path={state.path} />;
  if (state.kind === "done") return <Result path={state.path} text={state.text} onReset={reset} />;

  return (
    <div className="flex h-full flex-col gap-4 p-6">
      {state.kind === "failed" && (
        <Alert variant="destructive" className="shrink-0">
          <TriangleAlertIcon />
          <AlertTitle className="break-all">Could not convert {fileName(state.path)}</AlertTitle>
          <AlertDescription className="break-words">{state.message}</AlertDescription>
        </Alert>
      )}
      <button
        type="button"
        aria-label="Choose a file"
        aria-describedby="file-types"
        onClick={() => choose().catch((error) => toast.error(String(error)))}
        className={cn(
          "flex min-h-0 flex-1 cursor-pointer flex-col items-center justify-center gap-4 rounded-xl border-2 border-dashed p-8 text-center transition-colors outline-none hover:bg-muted/50 focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50",
          dragging && "border-primary bg-muted",
        )}
      >
        <FileUpIcon className="size-10 text-muted-foreground" strokeWidth={1.5} />
        <span className="text-2xl font-semibold tracking-tight">
          {dragging ? "Drop it to convert" : "Drop a file to turn it into Markdown"}
        </span>
        <span id="file-types" className="max-w-md text-sm text-muted-foreground">
          PDF, Word, Excel, PowerPoint, Outlook, EPUB, web pages and more. Your file stays on this computer.
        </span>
        <span className={cn(buttonVariants({ size: "lg" }), "mt-2")}>Choose a file</span>
      </button>
    </div>
  );
}

function Working({ path }: { path: string }) {
  const [slow, setSlow] = useState(false);

  useEffect(() => {
    const timer = setTimeout(() => setSlow(true), 8000);
    return () => clearTimeout(timer);
  }, []);

  return (
    <div className="flex h-full flex-col items-center justify-center gap-4 p-8 text-center">
      <Spinner className="size-8 text-muted-foreground motion-reduce:animate-none" />
      <div role="status" className="grid gap-1">
        <p className="text-lg font-medium break-all">Reading {fileName(path)}</p>
        {slow && <p className="text-sm text-muted-foreground">Still working. Large files can take a few minutes.</p>}
      </div>
      <Button variant="outline" onClick={() => api.cancelConvert()}>
        Cancel
      </Button>
    </div>
  );
}

function Result({ path, text, onReset }: { path: string; text: string; onReset: () => void }) {
  const heading = useRef<HTMLHeadingElement>(null);
  const name = fileName(path);
  const extension = name.includes(".") ? name.split(".").pop() : undefined;

  // Tells screen readers that the file is ready.
  useEffect(() => heading.current?.focus(), [path, text]);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      toast.success("Copied");
    } catch {
      toast.error("Could not copy. Use Save instead.");
    }
  };

  const save = async () => {
    try {
      if (await api.saveMarkdown(path, text)) toast.success("Saved");
    } catch (error) {
      toast.error(String(error));
    }
  };

  return (
    <div className="flex h-full flex-col">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2 border-b px-6 py-3">
        <div className="flex min-w-48 flex-1 items-center gap-2">
          <h1 ref={heading} tabIndex={-1} title={name} className="truncate font-medium outline-none">
            {name}
          </h1>
          {extension && (
            <Badge variant="secondary" className="uppercase">
              {extension}
            </Badge>
          )}
        </div>
        <div className="flex gap-2">
          <Button variant="ghost" onClick={onReset}>
            <PlusIcon /> New file
          </Button>
          <Button variant="outline" onClick={save}>
            <SaveIcon /> Save
          </Button>
          <Button onClick={copy}>
            <CopyIcon /> Copy
          </Button>
        </div>
      </div>
      <pre
        tabIndex={0}
        aria-label="Markdown"
        className="min-h-0 flex-1 overflow-auto px-6 py-4 font-mono text-[13px] leading-relaxed whitespace-pre-wrap outline-none select-text [overflow-wrap:anywhere] focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:ring-inset"
      >
        {text.slice(0, PREVIEW_LIMIT)}
      </pre>
      {text.length > PREVIEW_LIMIT && (
        <p className="border-t bg-muted px-6 py-2 text-sm">
          This is a long document, so only the first part is shown. Copy and Save include all of it.
        </p>
      )}
    </div>
  );
}
