import { currentMonitor, getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef } from "react";
import { api } from "@/lib/api";

const appWindow = getCurrentWindow();

/** Small on purpose: stretched over the whole screen, it is already half blurred. */
const WIDTH = 192;
const BLUR = 7;

/** The grey levels that the wallpaper is spread over. Any picture then has visible shapes, and text stays readable. */
const DARKEST = 45;
const LIGHTEST = 205;
/** More than this turns the noise of an almost black picture into stains. */
const STRONGEST = 5;

/** Without this, the glass over a nearly black or nearly white wallpaper is just a flat colour. */
function evenOut(context: CanvasRenderingContext2D) {
  const image = context.getImageData(0, 0, context.canvas.width, context.canvas.height);
  const { data } = image;
  const levels: number[] = [];
  for (let i = 0; i < data.length; i += 4) levels.push(0.21 * data[i] + 0.72 * data[i + 1] + 0.07 * data[i + 2]);
  levels.sort((a, b) => a - b);
  const low = levels[Math.floor(levels.length * 0.02)];
  const high = levels[Math.floor(levels.length * 0.98)];
  const strength = Math.min((LIGHTEST - DARKEST) / Math.max(high - low, 1), STRONGEST);
  // The middle of the picture stays as light or dark as it was, as far as that fits.
  const reach = ((high - low) * strength) / 2;
  const middle = Math.min(Math.max((low + high) / 2, DARKEST + reach), LIGHTEST - reach);
  for (let i = 0; i < data.length; i++) if (i % 4 !== 3) data[i] = (data[i] - (low + high) / 2) * strength + middle;
  context.putImageData(image, 0, 0);
}

/**
 * The wallpaper, blurred, behind everything else. It stays where the real one is while the window moves, which makes
 * the window look like frosted glass. `bg-glass` tints it, and `frost` adds the matte surface. Without a wallpaper there is just the plain background.
 */
export function Glass() {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    let shown: number | null = null;
    let stopped = false;

    const place = async () => {
      const [monitor, position] = await Promise.all([currentMonitor(), appWindow.innerPosition()]);
      const element = canvas.current;
      if (!monitor || !element) return;
      const { scaleFactor: scale, size } = monitor;
      element.style.width = `${size.width / scale}px`;
      element.style.height = `${size.height / scale}px`;
      element.style.transform = `translate(${(monitor.position.x - position.x) / scale}px, ${(monitor.position.y - position.y) / scale}px)`;
    };

    const draw = async () => {
      const version = await api.wallpaperVersion();
      if (version === shown || stopped) return;
      shown = version;
      const element = canvas.current;
      const context = element?.getContext("2d", { willReadFrequently: true });
      const monitor = await currentMonitor();
      if (!element || !context || !monitor) return;
      element.width = WIDTH;
      element.height = Math.round((WIDTH * monitor.size.height) / monitor.size.width);
      if (version === null) return;

      const picture = await createImageBitmap(new Blob([await api.wallpaper()]));
      // Fills the screen like Windows does, and a little more, so the blur has no pale edges.
      const extra = BLUR * 4;
      const fit = Math.max((element.width + extra) / picture.width, (element.height + extra) / picture.height);
      const [width, height] = [picture.width * fit, picture.height * fit];
      context.filter = `blur(${BLUR}px)`;
      context.imageSmoothingQuality = "high";
      context.drawImage(picture, (element.width - width) / 2, (element.height - height) / 2, width, height);
      picture.close();
      evenOut(context);
    };

    // Only decoration, so a picture that cannot be shown is no reason for a message.
    const refresh = () => void draw().catch(() => {});
    const move = () => void place().catch(() => {});
    refresh();
    move();
    window.addEventListener("focus", refresh);
    const stops = [appWindow.onMoved(move), appWindow.onResized(move), appWindow.onScaleChanged(move)];
    return () => {
      stopped = true;
      window.removeEventListener("focus", refresh);
      for (const stop of stops) void stop.then((stop) => stop());
    };
  }, []);

  return (
    <div aria-hidden className="pointer-events-none absolute inset-0 -z-10 overflow-hidden bg-background">
      <canvas ref={canvas} className="absolute top-0 left-0 max-w-none origin-top-left opacity-45 [filter:contrast(0.35)_brightness(1.6)_saturate(2.6)] dark:opacity-60 dark:[filter:brightness(0.66)_saturate(1.4)]" />
      <div className="absolute inset-0 bg-glass" />
      <div className="frost absolute inset-0" />
    </div>
  );
}
