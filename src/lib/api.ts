/** The commands in src-tauri/src/lib.rs. */
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";

export type Target = {
  id: string;
  name: string;
  kind: "desktop" | "code";
  status: "connected" | "outdated" | "notConnected" | "unreadable";
};

export type Settings = { allowedFolders: string[] };

export const api = {
  chooseFile: () => invoke<string | null>("choose_file"),
  /** Resolves to null when the user cancelled. */
  convertFile: (path: string) => invoke<string | null>("convert_file", { path }),
  cancelConvert: () => invoke<void>("cancel_convert"),
  /** Resolves to false when the dialog was closed without saving. */
  saveMarkdown: (source: string, text: string) => invoke<boolean>("save_markdown", { source, text }),
  getSettings: () => invoke<Settings>("get_settings"),
  addFolder: () => invoke<Settings>("add_folder"),
  removeFolder: (folder: string) => invoke<Settings>("remove_folder", { folder }),
  claudeTargets: () => invoke<Target[]>("claude_targets"),
  connectClaude: (id: string) => invoke<Target[]>("connect_claude", { id }),
  disconnectClaude: (id: string) => invoke<Target[]>("disconnect_claude", { id }),
};

/** Calls back when files are dragged over or dropped on the window. Returns a stop function. */
export function onFileDrop(handlers: { hover: (over: boolean) => void; drop: (paths: string[]) => void }) {
  const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
    handlers.hover(payload.type === "enter" || payload.type === "over");
    if (payload.type === "drop" && payload.paths.length > 0) handlers.drop(payload.paths);
  });
  return () => void stop.then((off) => off());
}

export const fileName = (path: string) => path.split(/[\\/]/).pop() || path;
