import { CheckIcon, CopyIcon, FolderIcon, FolderPlusIcon, XIcon } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { toast } from "sonner";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Item, ItemActions, ItemContent, ItemDescription, ItemMedia, ItemTitle } from "@/components/ui/item";
import { Spinner } from "@/components/ui/spinner";
import { api, fileName, type AiApp, type Settings } from "@/lib/api";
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

  const connected = apps?.some((app) => app.status === "connected");
  const example = `Find the newest document in my ${folders?.[0] ? fileName(folders[0]) || folders[0] : "Documents"} folder and summarize it.`;

  return (
    <div className="mx-auto grid max-w-xl gap-8 px-6 py-8">
      <Step number={1} done={!!folders?.length && !folderProblem} title="Choose folders your AI can read">
        <p className="text-muted-foreground">
          Connected apps can open documents in these folders and nowhere else. The text they read is sent to that app.
        </p>
        {folderProblem ? (
          <Alert variant="destructive">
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
          <>
            {folders?.map((folder) => (
              <Item key={folder} variant="outline" size="sm">
                <ItemMedia>
                  <FolderIcon className="size-4 text-muted-foreground" />
                </ItemMedia>
                <ItemContent className="min-w-0">
                  <ItemTitle className="line-clamp-none wrap-anywhere">{folder}</ItemTitle>
                </ItemContent>
                <ItemActions>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    aria-label={`Remove ${folder}`}
                    title="Remove"
                    onClick={() => run(folder, async () => showFolders(await api.removeFolder(folder)))}
                  >
                    <XIcon />
                  </Button>
                </ItemActions>
              </Item>
            ))}
            <Button
              variant={folders?.length === 0 ? "default" : "outline"}
              className="justify-self-start"
              onClick={() => run("folders", async () => showFolders(await api.addFolder()))}
            >
              <FolderPlusIcon /> Add folder
            </Button>
          </>
        )}
      </Step>

      <Step number={2} done={connected} title="Connect your AI apps">
        {!apps && !appsProblem && <Spinner className="text-muted-foreground" />}
        {appsProblem && <p className="text-destructive">{appsProblem}</p>}
        {apps?.length === 0 && (
          <p className="text-muted-foreground">
            No AI apps were found. Open Claude, Codex, Antigravity, Cursor or VS Code once, then come back here.
          </p>
        )}
        {apps?.map((app) => (
          <Item key={app.id} variant="outline" size="sm">
            <ItemContent className="min-w-0">
              <ItemTitle className="line-clamp-none wrap-anywhere">{app.name}</ItemTitle>
              <ItemDescription className={cn("line-clamp-none wrap-anywhere", app.problem && "text-destructive")}>
                {app.problem ?? statusText[app.status]}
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
          <details className="text-muted-foreground">
            <summary className="cursor-pointer rounded font-medium text-foreground outline-none focus-visible:ring-3 focus-visible:ring-ring/50">
              Manual setup for other apps
            </summary>
            <div className="mt-3 grid gap-3">
              <p>Most AI apps that support MCP accept this in their settings file. Restart the app afterwards.</p>
              <pre className="overflow-x-auto rounded-lg border bg-muted p-3 font-mono text-xs text-foreground select-text">
                {manual}
              </pre>
              <Button variant="outline" className="justify-self-start" onClick={() => copy(manual)}>
                <CopyIcon /> Copy setup
              </Button>
            </div>
          </details>
        )}
      </Step>

      <Step number={3} title="Restart the app and ask">
        <p className="text-muted-foreground">
          Close the AI app completely and open it again. After that, folder changes work right away. Try asking:
        </p>
        <Item variant="muted" size="sm">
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
  );
}

function Step({ number, done, title, children }: { number: number; done?: boolean; title: string; children: ReactNode }) {
  return (
    <section className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 text-sm">
      <div
        aria-hidden
        className={cn(
          "grid size-7 place-items-center rounded-full border text-sm font-medium",
          done && "border-primary bg-primary text-primary-foreground",
        )}
      >
        {done ? <CheckIcon className="size-4" /> : number}
      </div>
      <div className="grid gap-3">
        <h2 className="text-base leading-7 font-semibold">{title}</h2>
        {children}
      </div>
    </section>
  );
}
