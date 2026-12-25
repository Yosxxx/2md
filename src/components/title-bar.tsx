import { getCurrentWindow } from "@tauri-apps/api/window";
import { CopyIcon, MinusIcon, SquareIcon, XIcon } from "lucide-react";
import { useEffect, useState, type ComponentProps } from "react";
import { Logo } from "@/components/logo";
import { cn } from "@/lib/utils";

const appWindow = getCurrentWindow();

type Props<Page extends string> = {
  pages: { id: Page; name: string }[];
  page: Page;
  onPage: (page: Page) => void;
};

/** Replaces the title bar of Windows. Dragging and double clicking work through `data-tauri-drag-region`. */
export function TitleBar<Page extends string>({ pages, page, onPage }: Props<Page>) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const update = () => void appWindow.isMaximized().then(setMaximized);
    update();
    const stop = appWindow.onResized(update);
    return () => void stop.then((stop) => stop());
  }, []);

  return (
    <header
      data-tauri-drag-region
      className="@container flex h-[2.875rem] shrink-0 items-stretch border-b bg-foreground/5"
    >
      <span data-tauri-drag-region className="flex shrink-0 items-center gap-2 pr-3 pl-3.5 @max-[38rem]:pr-1">
        <Logo className="pointer-events-none size-7" />
        <span className="pointer-events-none text-[0.9375rem] font-bold @max-[38rem]:hidden">2md</span>
      </span>
      <nav aria-label="Pages" className="flex items-center gap-1.5 @max-[38rem]:gap-0">
        {pages.map(({ id, name }) => (
          <button
            key={id}
            type="button"
            aria-current={page === id ? "page" : undefined}
            onClick={() => onPage(id)}
            className={cn(
              "h-[1.875rem] rounded-md px-3 text-sm font-medium whitespace-nowrap text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 @max-[38rem]:px-2",
              page === id && "bg-foreground/10 text-foreground",
            )}
          >
            {name}
          </button>
        ))}
      </nav>
      <div className="ml-auto flex">
        <WindowButton aria-label="Minimize" onClick={() => appWindow.minimize()}>
          <MinusIcon />
        </WindowButton>
        <WindowButton aria-label={maximized ? "Restore" : "Maximize"} onClick={() => appWindow.toggleMaximize()}>
          {maximized ? <CopyIcon className="-scale-x-100" /> : <SquareIcon />}
        </WindowButton>
        <WindowButton aria-label="Close" className="hover:bg-red-700 hover:text-white" onClick={() => appWindow.close()}>
          <XIcon />
        </WindowButton>
      </div>
    </header>
  );
}

function WindowButton({ className, ...props }: ComponentProps<"button">) {
  return (
    <button
      type="button"
      // As in other Windows programs: the keyboard has Alt+F4 and the Windows key with the arrows.
      tabIndex={-1}
      className={cn(
        "grid w-[46px] place-items-center text-muted-foreground outline-none hover:bg-foreground/10 hover:text-foreground [&_svg]:size-3.5 [&_svg]:stroke-[1.5]",
        className,
      )}
      {...props}
    />
  );
}
