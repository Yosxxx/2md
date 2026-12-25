import { useEffect, useState } from "react";
import { AppsPage } from "@/components/apps-page";
import { FilesPage } from "@/components/files-page";
import { Glass } from "@/components/glass";
import { SettingsPage } from "@/components/settings-page";
import { TitleBar } from "@/components/title-bar";
import { Toaster } from "@/components/ui/sonner";
import { onFileDrop } from "@/lib/api";
import { useTheme, useView } from "@/lib/preferences";
import { useFiles } from "@/lib/use-files";

type Page = "files" | "apps" | "settings";

const pages: { id: Page; name: string }[] = [
  { id: "files", name: "Files" },
  { id: "apps", name: "Connect AI" },
  { id: "settings", name: "Settings" },
];

export function App() {
  const [page, setPage] = useState<Page>("files");
  const [view, setView] = useView();
  const [theme, setTheme] = useTheme();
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

  const goTo = (page: Page) => {
    setPage(page);
    if (page === "files") setOpen(undefined);
  };

  return (
    <div className="relative isolate flex h-screen flex-col select-none">
      <Glass />
      <TitleBar pages={pages} page={page} onPage={goTo} />
      <div className="relative min-h-0 flex-1">
        {/* All stay in place while hidden, so nothing is lost when switching. */}
        <main hidden={page !== "files"} className="h-full">
          <FilesPage files={files} view={view} />
        </main>
        <main hidden={page !== "apps"} className="h-full overflow-y-auto">
          <AppsPage />
        </main>
        <main hidden={page !== "settings"} className="h-full overflow-y-auto">
          <SettingsPage theme={theme} onTheme={setTheme} view={view} onView={setView} />
        </main>

        {/* Solid, so its text does not mix with the page below. */}
        {dragging && (
          <div className="pointer-events-none absolute inset-0 z-50 grid place-items-center bg-background text-[2rem] font-bold tracking-tight shadow-[inset_0_0_120px_-20px_var(--status)]">
            Drop to convert
          </div>
        )}
      </div>
      <Toaster theme={theme} position="bottom-right" />
    </div>
  );
}
