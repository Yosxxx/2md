import { FileUpIcon, PlusIcon, SaveIcon } from "lucide-react";
import { toast } from "sonner";
import { FileCard } from "@/components/file-card";
import { Button, buttonVariants } from "@/components/ui/button";
import { Spinner } from "@/components/ui/spinner";
import { Viewer } from "@/components/viewer";
import { api } from "@/lib/api";
import type { Files } from "@/lib/use-files";
import { cn } from "@/lib/utils";

export function FilesPage({ files }: { files: Files }) {
  const { files: list, progress, open, setOpen, add, remove, clear } = files;
  const choose = () => api.chooseFiles().then(add, (error) => toast.error(String(error)));

  if (open) return <Viewer key={open.id} file={open} onClose={() => setOpen(undefined)} />;
  if (list.length === 0 && !progress) return <DropArea onChoose={choose} />;

  const done = list.filter((file) => file.status === "done");
  const failed = list.filter((file) => file.status === "failed").length;

  const saveAll = async () => {
    try {
      const folder = await api.saveAll(done.map((file) => file.id));
      if (folder) toast.success(`Saved ${done.length} files`, { description: folder });
    } catch (error) {
      toast.error(String(error));
    }
  };

  return (
    <div className="flex h-full flex-col">
      <header className="flex flex-wrap items-center gap-2 border-b px-6 py-3">
        <div role="status" className="mr-auto flex min-h-8 items-center gap-2 font-medium">
          {progress ? (
            <>
              <Spinner className="text-muted-foreground motion-reduce:animate-none" />
              {progress.total === 0
                ? "Looking for documents"
                : `Converting ${Math.min(progress.done + 1, progress.total)} of ${progress.total}`}
            </>
          ) : (
            [done.length > 0 && `${done.length} converted`, failed > 0 && `${failed} failed`].filter(Boolean).join(", ")
          )}
        </div>
        {progress ? (
          <Button variant="outline" onClick={() => api.cancelConvert()}>
            Cancel
          </Button>
        ) : (
          <Button variant="ghost" onClick={clear}>
            Clear list
          </Button>
        )}
        {done.length > 1 && (
          <Button variant="outline" onClick={saveAll}>
            <SaveIcon /> Save all
          </Button>
        )}
        <Button onClick={choose}>
          <PlusIcon /> Add files
        </Button>
      </header>
      <ul
        aria-label="Files"
        className="grid min-h-0 flex-1 grid-cols-[repeat(auto-fill,minmax(min(11rem,100%),1fr))] content-start gap-4 overflow-y-auto p-6 pb-24"
      >
        {list.map((file) => (
          <FileCard
            key={file.id}
            file={file}
            onOpen={() => setOpen(file.id)}
            onRetry={() => add([file.path])}
            onRemove={() => remove(file.id)}
          />
        ))}
      </ul>
    </div>
  );
}

function DropArea({ onChoose }: { onChoose: () => void }) {
  return (
    <div className="flex h-full flex-col overflow-y-auto p-6">
      <button
        type="button"
        aria-label="Choose files"
        aria-describedby="file-types"
        onClick={onChoose}
        className="flex flex-[1_0_auto] cursor-pointer flex-col items-center justify-center gap-4 rounded-xl border-2 border-dashed p-8 text-center transition-colors outline-none hover:bg-muted/50 focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50"
      >
        <FileUpIcon className="size-10 text-muted-foreground" strokeWidth={1.5} />
        <span className="text-2xl font-semibold tracking-tight text-balance">
          Drop files or a folder to turn them into Markdown
        </span>
        <span id="file-types" className="max-w-md text-sm text-muted-foreground">
          PDF, Word, Excel, PowerPoint, Outlook, EPUB, web pages and more. Your files stay on this computer.
        </span>
        <span className={cn(buttonVariants({ size: "lg" }), "mt-2")}>Choose files</span>
      </button>
    </div>
  );
}
