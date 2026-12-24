import { useCallback, useRef, useState } from "react";
import { toast } from "sonner";
import { api } from "./api";

type Done = { kind: "done"; path: string; text: string };

export type ConvertState =
  | { kind: "empty" }
  | { kind: "working"; path: string }
  | { kind: "failed"; path: string; message: string }
  | Done;

export function useConverter() {
  const [state, setState] = useState<ConvertState>({ kind: "empty" });
  const busy = useRef(false);
  const lastDone = useRef<Done | null>(null);

  const convert = useCallback(async (path: string) => {
    if (busy.current) {
      toast.info("Still reading the current file. Cancel it first to open another.");
      return;
    }
    busy.current = true;
    setState({ kind: "working", path });
    try {
      const text = await api.convertFile(path);
      if (text === null) {
        // Cancelled, so go back to what was there before.
        setState(lastDone.current ?? { kind: "empty" });
      } else {
        lastDone.current = { kind: "done", path, text };
        setState(lastDone.current);
      }
    } catch (error) {
      setState({ kind: "failed", path, message: String(error) });
    } finally {
      busy.current = false;
    }
  }, []);

  const choose = useCallback(async () => {
    const path = await api.chooseFile();
    if (path) await convert(path);
  }, [convert]);

  const reset = useCallback(() => {
    lastDone.current = null;
    setState({ kind: "empty" });
  }, []);

  return { state, convert, choose, reset };
}
