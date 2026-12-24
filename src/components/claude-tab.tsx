import { CheckIcon, CopyIcon, FolderIcon, FolderPlusIcon, XIcon } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Item, ItemActions, ItemContent, ItemDescription, ItemMedia, ItemTitle } from "@/components/ui/item";
import { api, fileName, type Target } from "@/lib/api";
import { cn } from "@/lib/utils";

const statusText: Record<Target["status"], string> = {
  connected: "Connected",
  outdated: "Needs to be connected again",
  notConnected: "Not connected",
  unreadable: "Its settings file is damaged, so it cannot be changed",
};

const nextStep: Record<Target["kind"], string> = {
  desktop: "Quit Claude Desktop completely and open it again to finish.",
  code: "Start a new Claude Code session to finish.",
};

export function ClaudeTab() {
  const [folders, setFolders] = useState<string[]>();
  const [targets, setTargets] = useState<Target[]>();
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(() => {
    api.getSettings().then((settings) => setFolders(settings.allowedFolders), (error) => toast.error(String(error)));
    api.claudeTargets().then(setTargets, (error) => toast.error(String(error)));
  }, []);

  // Claude may have been installed or changed while this window was in the background.
  useEffect(() => {
    refresh();
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [refresh]);

  /** One change at a time, with errors shown. */
  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    try {
      await action();
    } catch (error) {
      toast.error(String(error));
    } finally {
      setBusy(false);
    }
  };

  const toggle = (target: Target) =>
    run(async () => {
      const connected = target.status === "connected";
      setTargets(await (connected ? api.disconnectClaude(target.id) : api.connectClaude(target.id)));
      toast.success(`${connected ? "Disconnected" : "Connected"} ${target.name}`, { description: nextStep[target.kind] });
    });

  const connected = targets?.filter((target) => target.status === "connected") ?? [];
  const example = `Find the newest document in my ${folders?.[0] ? fileName(folders[0]) : "Documents"} folder and summarize it.`;

  return (
    <div className="mx-auto grid max-w-xl gap-8 px-6 py-8">
      <Step number={1} done={!!folders?.length} title="Choose folders Claude can read">
        <p className="text-muted-foreground">
          Claude can open documents in these folders and nowhere else. The text it reads is sent to Claude.
        </p>
        {folders?.map((folder) => (
          <Item key={folder} variant="outline" size="sm">
            <ItemMedia>
              <FolderIcon className="size-4 text-muted-foreground" />
            </ItemMedia>
            <ItemContent>
              <ItemTitle className="line-clamp-none break-all">{folder}</ItemTitle>
            </ItemContent>
            <ItemActions>
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={`Remove ${folder}`}
                title="Remove"
                disabled={busy}
                onClick={() => run(async () => setFolders((await api.removeFolder(folder)).allowedFolders))}
              >
                <XIcon />
              </Button>
            </ItemActions>
          </Item>
        ))}
        <Button
          variant={folders?.length === 0 ? "default" : "outline"}
          className="justify-self-start"
          disabled={busy}
          onClick={() => run(async () => setFolders((await api.addFolder()).allowedFolders))}
        >
          <FolderPlusIcon /> Add folder
        </Button>
      </Step>

      <Step number={2} done={connected.length > 0} title="Connect Claude">
        {targets?.length === 0 && (
          <p className="text-muted-foreground">
            Claude was not found on this computer. Install Claude Desktop, open it once, then come back here.
          </p>
        )}
        {targets?.map((target) => (
          <Item key={target.id} variant="outline" size="sm">
            <ItemContent>
              <ItemTitle>{target.name}</ItemTitle>
              <ItemDescription className={cn(target.status === "unreadable" && "text-destructive")}>
                {statusText[target.status]}
              </ItemDescription>
            </ItemContent>
            <ItemActions>
              <Button
                variant={target.status === "connected" ? "outline" : "default"}
                aria-label={`${target.status === "connected" ? "Disconnect" : "Connect"} ${target.name}`}
                disabled={busy || target.status === "unreadable"}
                onClick={() => toggle(target)}
              >
                {target.status === "connected" ? "Disconnect" : "Connect"}
              </Button>
            </ItemActions>
          </Item>
        ))}
      </Step>

      <Step number={3} title="Restart Claude and ask">
        <p className="text-muted-foreground">
          Quit Claude completely and open it again. After that, folder changes work right away. Try asking:
        </p>
        <Item variant="muted" size="sm">
          <ItemContent>
            <ItemTitle className="line-clamp-none font-normal">{example}</ItemTitle>
          </ItemContent>
          <ItemActions>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="Copy the example"
              title="Copy"
              onClick={() =>
                navigator.clipboard.writeText(example).then(
                  () => toast.success("Copied"),
                  () => toast.error("Could not copy"),
                )
              }
            >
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
    <section className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4">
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
