/** Makes the window behave like an app and not like a web page. */

/** The same limits as a double click in Windows, a little wider for unsteady hands. */
const DOUBLE_CLICK = { time: 500, distance: 10 };

/** Reload, print, back and forward would lose the converted files. */
const isBrowserKey = (event: KeyboardEvent) => {
  const key = event.key.toLowerCase();
  if (key === "f5" || key === "f7") return true;
  if (event.ctrlKey && ["r", "p", "s", "u"].includes(key)) return true;
  return event.altKey && (key === "arrowleft" || key === "arrowright");
};

export function behaveLikeAnApp() {
  // The second half of a double click would press whatever is under the pointer by
  // then: Disconnect right after Connect, or the next folder after removing one.
  let last = { time: -Infinity, x: 0, y: 0 };
  window.addEventListener(
    "click",
    (event) => {
      const fromKeyboard = event.detail === 0;
      if (fromKeyboard || !(event.target as Element).closest("button, [role=menuitem]")) return;
      const samePlace = Math.hypot(event.clientX - last.x, event.clientY - last.y) < DOUBLE_CLICK.distance;
      if (samePlace && event.timeStamp - last.time < DOUBLE_CLICK.time) {
        event.preventDefault();
        event.stopPropagation();
      } else {
        last = { time: event.timeStamp, x: event.clientX, y: event.clientY };
      }
    },
    true,
  );

  if (!import.meta.env.PROD) return;
  window.addEventListener("keydown", (event) => isBrowserKey(event) && event.preventDefault(), true);
  window.addEventListener("contextmenu", (event) => event.preventDefault());
}
