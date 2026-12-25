import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { api, type Progress } from "./api";

export type FileItem = {
  id: number;
  path: string;
  status: "waiting" | "reading" | "done" | "failed";
  /** How far it is while reading. Only long PDFs tell. */
  percent?: number;
  /** The start of the text, once done. */
  preview?: string;
  /** Why it failed. */
  message?: string;
};

const isUnfinished = (file: FileItem) => file.status === "waiting" || file.status === "reading";

/** The converted files, newest first. Files added during a conversion wait their turn. */
export function useFiles() {
  const [files, setFiles] = useState<FileItem[]>([]);
  const [progress, setProgress] = useState<{ done: number; total: number }>();
  const [openId, setOpenId] = useState<number>();
  const queue = useRef<string[][]>([]);
  const running = useRef(false);

  // Results that are no longer in the list do not need to stay in memory.
  const known = useRef<number[]>([]);
  useEffect(() => {
    const ids = files.map((file) => file.id);
    const gone = known.current.filter((id) => !ids.includes(id));
    if (gone.length > 0) void api.discardResults(gone);
    known.current = ids;
  }, [files]);

  const onProgress = useCallback((event: Progress) => {
    const change = (id: number, update: Partial<FileItem>) =>
      setFiles((files) => files.map((file) => (file.id === id ? { ...file, ...update } : file)));
    // Converting a file again replaces the old result, but only once there is a new one.
    const finish = (id: number, update: Partial<FileItem>) => {
      setFiles((files) => {
        const path = files.find((file) => file.id === id)?.path;
        return files
          .filter((file) => file.id === id || file.path !== path || isUnfinished(file))
          .map((file) => (file.id === id ? { ...file, ...update } : file));
      });
      count(1, 0);
    };
    const count = (done: number, total: number) =>
      setProgress((now) => ({ done: (now?.done ?? 0) + done, total: (now?.total ?? 0) + total }));

    if (event.type === "found") {
      setFiles((files) => [...event.files.map((file) => ({ ...file, status: "waiting" as const })), ...files]);
      count(0, event.files.length);
    } else if (event.type === "started") {
      change(event.id, { status: "reading" });
    } else if (event.type === "reading") {
      change(event.id, { percent: event.percent });
    } else if (event.type === "done") {
      finish(event.id, { status: "done", preview: event.preview });
    } else {
      finish(event.id, { status: "failed", message: event.message });
    }
  }, []);

  const add = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;
      queue.current.push(paths);
      if (running.current) return;
      running.current = true;
      setProgress({ done: 0, total: 0 });

      let results: Progress[] = [];
      while (queue.current.length > 0) {
        try {
          const finished = await api.convertFiles(queue.current.shift()!, (event) => {
            results.push(event);
            onProgress(event);
          });
          if (!finished) {
            queue.current = [];
            results = [];
          }
        } catch (error) {
          toast.error(String(error));
        }
        // Whatever did not finish was cancelled.
        setFiles((files) => files.filter((file) => !isUnfinished(file)));
      }

      running.current = false;
      setProgress(undefined);
      // One file: people want to see it, not a list with one thing in it.
      const done = results.filter((event) => event.type === "done");
      const total = results.reduce((sum, event) => sum + (event.type === "found" ? event.files.length : 0), 0);
      if (total === 1 && done.length === 1) setOpenId((open) => open ?? done[0].id);
    },
    [onProgress],
  );

  const remove = useCallback((id: number) => {
    setFiles((files) => files.filter((file) => file.id !== id));
  }, []);

  const clear = useCallback(() => setFiles((files) => files.filter(isUnfinished)), []);

  return {
    files,
    progress,
    open: files.find((file) => file.id === openId),
    setOpen: setOpenId,
    add,
    remove,
    clear,
  };
}

export type Files = ReturnType<typeof useFiles>;

/** Copy and save, with a message about how it went. */
export async function copyFile(id: number) {
  try {
    await navigator.clipboard.writeText(await api.getText(id));
    toast.success("Copied");
  } catch {
    toast.error("Could not copy. Use Save instead.");
  }
}

export async function saveFile(id: number) {
  try {
    if (await api.saveOne(id)) toast.success("Saved");
  } catch (error) {
    toast.error(String(error));
  }
}
