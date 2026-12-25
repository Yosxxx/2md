import { FilesIcon, PlugIcon, type LucideIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { AppsPage } from "@/components/apps-page";
import { FilesPage } from "@/components/files-page";
import { Toaster } from "@/components/ui/sonner";
import { onFileDrop } from "@/lib/api";
import { useFiles } from "@/lib/use-files";
import { cn } from "@/lib/utils";

type Page = "files" | "apps";

const pages: { id: Page; name: string; icon: LucideIcon }[] = [
  { id: "files", name: "Files", icon: FilesIcon },
  { id: "apps", name: "Connect AI", icon: PlugIcon },
];

export function App() {
  const [page, setPage] = useState<Page>("files");
  const [dragging, setDragging] = useState(false);
  const files = useFiles();
  const { add, setOpen } = files;

  useEffect(
    () =>
      onFileDrop({
        hover: setDragging,
        drop: (paths) => {
          setPage("files");
          setOpen(undefined);
          void add(paths);
        },
      }),
    [add, setOpen],
  );

  return (
    <div className="flex h-screen select-none">
      <nav aria-label="Pages" className="flex w-44 shrink-0 flex-col gap-1 overflow-y-auto border-r bg-sidebar p-3">
        {pages.map(({ id, name, icon: Icon }) => (
          <button
            key={id}
            type="button"
            aria-current={page === id ? "page" : undefined}
            onClick={() => {
              setPage(id);
              if (id === "files") setOpen(undefined);
            }}
            className={cn(
              "flex items-center gap-2.5 rounded-lg px-3 py-2 text-left text-sm font-medium text-muted-foreground outline-none hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50",
              page === id && "bg-muted text-foreground",
            )}
          >
            <Icon className="size-4 shrink-0" />
            {name}
          </button>
        ))}
      </nav>

      <div className="relative min-w-0 flex-1">
        {/* Both stay in place while hidden, so nothing is lost when switching. */}
        <main hidden={page !== "files"} className="h-full">
          <FilesPage files={files} />
        </main>
        <main hidden={page !== "apps"} className="h-full overflow-y-auto">
          <AppsPage />
        </main>

        {/* Same place and shape as the empty drop area. Solid, so its text does not mix with the page below. */}
        {dragging && (
          <div className="pointer-events-none absolute inset-0 z-50 bg-background p-6">
            <div className="grid h-full place-items-center rounded-xl border-2 border-dashed border-primary text-2xl font-semibold tracking-tight">
              Drop to convert
            </div>
          </div>
        )}
      </div>
      <Toaster position="bottom-right" />
    </div>
  );
}
