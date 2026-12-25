/** Choices about the look of the window. Kept by the window itself: the MCP server has no use for them. */
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useState } from "react";

const views = ["list", "tiles"] as const;
const themes = ["system", "light", "dark"] as const;
export type View = (typeof views)[number];
export type Theme = (typeof themes)[number];

/** The first option is the one for people who never chose. */
function read<T extends string>(key: string, options: readonly T[]) {
  const saved = localStorage.getItem(key);
  return options.find((option) => option === saved) ?? options[0];
}

function usePreference<T extends string>(key: string, options: readonly T[], onChange?: (value: T) => void) {
  const [value, setValue] = useState(() => read(key, options));
  const change = useCallback(
    (value: T) => {
      localStorage.setItem(key, value);
      setValue(value);
      onChange?.(value);
    },
    [key, onChange],
  );
  return [value, change] as const;
}

const windowsIsDark = window.matchMedia("(prefers-color-scheme: dark)");

function applyTheme(theme: Theme) {
  const dark = theme === "system" ? windowsIsDark.matches : theme === "dark";
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  // The frame and the windows for choosing files. Only looks, so a problem with it does not matter.
  getCurrentWindow().setTheme(theme === "system" ? null : theme).catch(() => {});
}

/** Before the first page is drawn, and again when Windows changes. */
export function followTheme() {
  const update = () => applyTheme(read("theme", themes));
  update();
  windowsIsDark.addEventListener("change", update);
}

export const useView = () => usePreference("view", views);
export const useTheme = () => usePreference("theme", themes, applyTheme);
