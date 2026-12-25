import { CopyIcon, FolderIcon, FolderPlusIcon, XIcon } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { toast } from "sonner";
import { gutter, PageHeading, SectionLabel, StatusDot } from "@/components/page";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Item, ItemActions, ItemContent, ItemDescription, ItemMedia, ItemTitle } from "@/components/ui/item";
import { Spinner } from "@/components/ui/spinner";
import { api, fileName, type AiApp, type Settings } from "@/lib/api";
import { hideUser, isUserFolder } from "@/lib/private";
import { cn } from "@/lib/utils";

const statusText: Record<AiApp["status"], string> = {
  connected: "Connected",
  outdated: "Needs to be connected again",
  notConnected: "Not connected",
  unreadable: "Its settings could not be read",
};

const copy = (text: string) =>
  navigator.clipboard.writeText(text).then(
    () => toast.success("Copied"),
    () => toast.error("Could not copy"),
  );

/** One line of a panel. */
const row = "rounded-none border-x-0 border-t border-b-0 border-border px-4 py-3 first:border-t-0";

export function AppsPage() {
  const [folders, setFolders] = useState<string[]>();
  const [folderProblem, setFolderProblem] = useState<string>();
  const [apps, setApps] = useState<AiApp[]>();
  const [appsProblem, setAppsProblem] = useState<string>();
  /** The app or folder that is being changed right now. */
  const [busy, setBusy] = useState<string>();
  /** Apps that were changed and may need a restart. */
  const [changed, setChanged] = useState<string[]>([]);
  const [manual, setManual] = useState<string>();

  const showFolders = useCallback((settings: Settings) => {
    setFolders(settings.allowedFolders);
    setFolderProblem(undefined);
  }, []);

  const refresh = useCallback(() => {
    api.getSettings().then(showFolders, (error) => setFolderProblem(String(error)));
    api.aiApps().then(
      (apps) => {
        setApps(apps);
        setAppsProblem(undefined);
      },
      (error) => setAppsProblem(String(error)),
    );
  }, [showFolders]);

  // An AI app may have been installed or changed while this window was in the background.
  useEffect(() => {
    refresh();
    api.manualSetup().then(setManual, () => {});
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [refresh]);

  const run = async (what: string, action: () => Promise<void>) => {
    if (busy) return;
    setBusy(what);
    try {
      await action();
    } catch (error) {
      toast.error(String(error), { duration: 10_000 });
    } finally {
      setBusy(undefined);
    }
  };

  const toggle = (app: AiApp) =>
    run(app.id, async () => {
      setApps(await (app.status === "connected" ? api.disconnectApp(app.id) : api.connectApp(app.id)));
      setChanged((ids) => [...ids.filter((id) => id !== app.id), app.id]);
    });

  const example = `Find the newest document in my ${folders?.[0] && !isUserFolder(folders[0]) ? fileName(folders[0]) || folders[0] : "Documents"} folder and summarize it.`;

  return (
    <>
      <PageHeading title="Connect AI">
        Your AI apps can open documents in the folders you choose, and nowhere else. The text they read is sent to that app.
      </PageHeading>
      <div className={cn("grid grid-cols-[minmax(0,1fr)] gap-7 pb-10", gutter)}>
        <Step
          title="1. Folders your AI can read"
          action={
            !folderProblem && (
              <Button
                variant={folders?.length === 0 ? "default" : "outline"}
                onClick={() => run("folders", async () => showFolders(await api.addFolder()))}
              >
                <FolderPlusIcon /> Add folder
              </Button>
            )
          }
        >
          {!folderProblem && folders?.length === 0 && (
            <p className="px-4 py-3 text-muted-foreground">No folders yet. Add one, so your AI apps can find your documents.</p>
          )}
          {folderProblem ? (
            <Alert variant="destructive" className="rounded-none border-0 bg-transparent px-4 py-3">
              <AlertTitle>Your folder list cannot be used</AlertTitle>
              <AlertDescription className="grid gap-2 wrap-anywhere">
                {folderProblem} No app can read your documents until this is fixed.
                <Button
                  variant="outline"
                  className="justify-self-start"
                  onClick={() => run("folders", async () => showFolders(await api.resetSettings()))}
                >
                  Start with an empty list
                </Button>
              </AlertDescription>
            </Alert>
          ) : (
            folders?.map((folder) => (
              <Item key={folder} className={row}>
                <ItemMedia>
                  <FolderIcon className="size-4 text-muted-foreground" />
                </ItemMedia>
                <ItemContent className="min-w-0">
                  <ItemTitle className="line-clamp-none wrap-anywhere">{isUserFolder(folder) ? "Your user folder" : fileName(folder) || folder}</ItemTitle>
                  <ItemDescription className="line-clamp-none text-[0.8125rem] wrap-anywhere">{hideUser(folder)}</ItemDescription>
                </ItemContent>
                <ItemActions>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    aria-label={`Remove ${hideUser(folder)}`}
                    title="Remove"
                    onClick={() => run(folder, async () => showFolders(await api.removeFolder(folder)))}
                  >
                    <XIcon />
                  </Button>
                </ItemActions>
              </Item>
            ))
          )}
        </Step>

        <Step title="2. Your AI apps">
          {!apps && !appsProblem && <Spinner className="m-4 text-muted-foreground" />}
          {appsProblem && <p className="px-4 py-3 text-destructive">{appsProblem}</p>}
          {apps?.length === 0 && (
            <p className="px-4 py-3 text-muted-foreground">
              No AI apps were found. Open Claude, Codex, Antigravity, Cursor or VS Code once, then come back here.
            </p>
          )}
          {apps?.map((app) => (
            <Item key={app.id} className={row}>
              <StatusDot className={cn(app.status === "notConnected" && "bg-muted-foreground/70", (app.status === "outdated" || app.status === "unreadable") && "bg-destructive")} />
              <ItemContent className="min-w-0">
                <ItemTitle className="line-clamp-none wrap-anywhere">{app.name}</ItemTitle>
                <ItemDescription className={cn("line-clamp-none text-[0.8125rem] wrap-anywhere", app.problem && "text-destructive")}>
                  {app.problem ? hideUser(app.problem) : statusText[app.status]}
                  {changed.includes(app.id) && !app.problem && `. ${app.nextStep}`}
                </ItemDescription>
              </ItemContent>
              <ItemActions>
                <Button
                  variant={app.status === "connected" ? "outline" : "default"}
                  aria-label={`${app.status === "connected" ? "Disconnect" : "Connect"} ${app.name}`}
                  aria-busy={busy === app.id}
                  disabled={app.status === "unreadable"}
                  onClick={() => toggle(app)}
                >
                  {busy === app.id && <Spinner />}
                  {app.status === "connected" ? "Disconnect" : "Connect"}
                </Button>
              </ItemActions>
            </Item>
          ))}
          {manual && (
            <details className="min-w-0 border-t px-4 py-3 text-muted-foreground first:border-t-0">
              <summary className="cursor-pointer rounded font-medium text-foreground outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
                Manual setup for other apps
              </summary>
              <div className="mt-3 grid grid-cols-[minmax(0,1fr)] gap-3">
                <p>
                  Most AI apps that support MCP accept this in their settings file. Restart the app afterwards. The name of your
                  user folder is hidden here, but it is in the copy, because the AI app needs it.
                </p>
                <pre className="overflow-x-auto rounded-lg border bg-muted p-3 font-mono text-xs text-foreground select-text">
                  {hideUser(manual)}
                </pre>
                <Button variant="outline" className="justify-self-start" onClick={() => copy(manual)}>
                  <CopyIcon /> Copy setup
                </Button>
              </div>
            </details>
          )}
        </Step>

        <Step title="3. Restart the app and ask">
          <p className="px-4 py-3 text-muted-foreground">
            Close the AI app completely and open it again. After that, folder changes work right away. Try asking:
          </p>
          <Item className={row}>
            <ItemContent className="min-w-0">
              <ItemTitle className="line-clamp-none font-normal wrap-anywhere select-text">{example}</ItemTitle>
            </ItemContent>
            <ItemActions>
              <Button variant="ghost" size="icon-sm" aria-label="Copy the example" title="Copy" onClick={() => copy(example)}>
                <CopyIcon />
              </Button>
            </ItemActions>
          </Item>
        </Step>
      </div>
    </>
  );
}

function Step({ title, action, children }: { title: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="grid grid-cols-[minmax(0,1fr)] gap-3 text-sm">
      <div className="flex min-h-8 flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <SectionLabel>{title}</SectionLabel>
        {action}
      </div>
      <div className="overflow-hidden rounded-xl border bg-card">{children}</div>
    </section>
  );
}
