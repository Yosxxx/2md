import { CopyIcon } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { toast } from "sonner";
import { gutter, PageHeading, SectionLabel, StatusDot } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Item, ItemActions, ItemContent, ItemDescription, ItemTitle } from "@/components/ui/item";
import { Spinner } from "@/components/ui/spinner";
import { api, type AiApp } from "@/lib/api";
import { hideUser } from "@/lib/private";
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
  const [apps, setApps] = useState<AiApp[]>();
  const [appsProblem, setAppsProblem] = useState<string>();
  /** The app that is being changed right now. */
  const [busy, setBusy] = useState<string>();
  /** Apps that were changed and may need a restart. */
  const [changed, setChanged] = useState<string[]>([]);
  const [manual, setManual] = useState<string>();

  const refresh = useCallback(() => {
    api.aiApps().then(
      (apps) => {
        setApps(apps);
        setAppsProblem(undefined);
      },
      (error) => setAppsProblem(String(error)),
    );
  }, []);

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

  const example = "Find the newest document in my Documents folder and summarize it.";

  return (
    <>
      <PageHeading title="Connect AI">
        Connect an app, and it can find and read the documents on this computer. The text it reads is sent to that app.
      </PageHeading>
      <div className={cn("grid grid-cols-[minmax(0,1fr)] gap-7 pb-10", gutter)}>
        <Step title="1. Your AI apps">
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

        <Step title="2. Restart the app and ask">
          <p className="px-4 py-3 text-muted-foreground">
            Close the AI app completely and open it again. Then try asking:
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

        <Step title="What stays private">
          <p className="px-4 py-3 text-muted-foreground">
            Apps can read all documents in your user folder and on other drives, so only connect apps you trust. They cannot read
            hidden folders, AppData (where browsers keep passwords), Windows and program folders, or network drives.
          </p>
        </Step>
      </div>
    </>
  );
}

function Step({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="grid grid-cols-[minmax(0,1fr)] gap-3 text-sm">
      <SectionLabel>{title}</SectionLabel>
      <div className="overflow-hidden rounded-xl border bg-card">{children}</div>
    </section>
  );
}
