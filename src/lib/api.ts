/** The commands in src-tauri/src/lib.rs. */
import { Channel, invoke as call, type InvokeArgs } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { hideUser } from "./private";

/** Messages about problems can contain paths. */
const invoke = <T>(command: string, args?: InvokeArgs) =>
  call<T>(command, args).catch((error: unknown): never => {
    throw hideUser(String(error));
  });

export type Progress =
  | { type: "found"; files: { id: number; path: string }[] }
  | { type: "started"; id: number }
  | { type: "reading"; id: number; percent: number }
  | { type: "done"; id: number; preview: string }
  | { type: "failed"; id: number; message: string };

export type AiApp = {
  id: string;
  name: string;
  status: "connected" | "outdated" | "notConnected" | "unreadable";
  problem: string | null;
  nextStep: string;
};

export type Settings = { allowedFolders: string[] };

export const api = {
  chooseFiles: () => invoke<string[]>("choose_files"),
  /** Files and folders. Resolves to false when the user cancelled. */
  convertFiles: (paths: string[], onProgress: (progress: Progress) => void) =>
    invoke<boolean>("convert_files", { paths, progress: new Channel<Progress>(onProgress) }),
  cancelConvert: () => invoke<void>("cancel_convert"),
  getText: (id: number) => invoke<string>("get_text", { id }),
  discardResults: (ids: number[]) => invoke<void>("discard_results", { ids }),
  /** Resolves to false when the dialog was closed without saving. */
  saveOne: (id: number) => invoke<boolean>("save_one", { id }),
  /** Resolves to the folder, or null when the dialog was closed. */
  saveAll: (ids: number[]) => invoke<string | null>("save_all", { ids }),

  getSettings: () => invoke<Settings>("get_settings"),
  resetSettings: () => invoke<Settings>("reset_settings"),
  addFolder: () => invoke<Settings>("add_folder"),
  removeFolder: (folder: string) => invoke<Settings>("remove_folder", { folder }),

  aiApps: () => invoke<AiApp[]>("ai_apps"),
  connectApp: (id: string) => invoke<AiApp[]>("connect_app", { id }),
  disconnectApp: (id: string) => invoke<AiApp[]>("disconnect_app", { id }),
  manualSetup: () => invoke<string>("manual_setup"),

  /** Changes when the picture on the desktop does. Null when there is none. */
  wallpaperVersion: () => invoke<number | null>("wallpaper_version"),
  wallpaper: () => invoke<ArrayBuffer>("wallpaper"),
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

/** The ending of a file name, when it looks like a file type. */
export const fileType = (path: string) => fileName(path).match(/[^.]\.([a-z0-9]{1,5})$/i)?.[1].toLowerCase();
