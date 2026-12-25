import { PlusIcon, SaveIcon } from "lucide-react";
import { toast } from "sonner";
import { DropScreen } from "@/components/drop-screen";
import { FileList, FileTiles, ProgressLine } from "@/components/file-views";
import { gutter, PageHeading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Viewer } from "@/components/viewer";
import { api } from "@/lib/api";
import type { View } from "@/lib/preferences";
import { hideUser } from "@/lib/private";
import type { Files } from "@/lib/use-files";
import { cn } from "@/lib/utils";

export function FilesPage({ files, view }: { files: Files; view: View }) {
  const { files: list, progress, open, setOpen, add, remove, clear } = files;
  const choose = () => api.chooseFiles().then(add, (error) => toast.error(String(error)));

  if (open) return <Viewer key={open.id} file={open} onClose={() => setOpen(undefined)} />;
  if (list.length === 0 && !progress) return <DropScreen onChoose={choose} />;

  const done = list.filter((file) => file.status === "done");
  const failed = list.filter((file) => file.status === "failed").length;

  const saveAll = async () => {
    try {
      const folder = await api.saveAll(done.map((file) => file.id));
      if (folder) toast.success(`Saved ${done.length} files`, { description: hideUser(folder) });
    } catch (error) {
      toast.error(String(error));
    }
  };

  const status = () => {
    if (!progress) return [done.length > 0 && `${done.length} converted`, failed > 0 && `${failed} failed`].filter(Boolean).join(", ");
    if (progress.total === 0) return "Looking for documents";
    if (progress.total === 1) return "Converting";
    const count = `Converting ${Math.min(progress.done + 1, progress.total)} of ${progress.total}`;
    return done.length > 0 ? `${count}. You can already open the ones that are ready.` : count;
  };

  const FileView = view === "tiles" ? FileTiles : FileList;

  return (
    // The list scrolls below the heading. When there is hardly any room left for it, the whole page does.
    <div className="h-full [container-type:size]">
      <div className="flex h-full flex-col [@container(max-height:20rem)]:block [@container(max-height:20rem)]:overflow-y-auto">
        <PageHeading
          title="Files"
          // Keeps the space of a scrollbar free, so the buttons line up with the list below.
          className="shrink-0 overflow-hidden [scrollbar-gutter:stable]"
          live
          actions={
            <>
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
            </>
          }
        >
          {status()}
        </PageHeading>
        <div className={cn("min-h-0 flex-1 overflow-y-auto pt-1 pb-10 [scrollbar-gutter:stable] [@container(max-height:20rem)]:overflow-visible", gutter)}>
          {progress?.total === 0 && <ProgressLine label="Looking for documents" className="mb-6" />}
          <FileView
            files={list}
            onOpen={(file) => setOpen(file.id)}
            onRetry={(file) => add([file.path])}
            onRemove={(file) => remove(file.id)}
          />
        </div>
      </div>
    </div>
  );
}
