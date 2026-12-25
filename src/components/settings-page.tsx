import { getVersion } from "@tauri-apps/api/app";
import { CheckIcon } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { Logo } from "@/components/logo";
import { gutter, PageHeading, SectionLabel, StatusDot } from "@/components/page";
import { releases, type Release } from "@/lib/changelog";
import type { Theme, View } from "@/lib/preferences";
import { cn } from "@/lib/utils";

type Props = { theme: Theme; onTheme: (theme: Theme) => void; view: View; onView: (view: View) => void };

export function SettingsPage({ theme, onTheme, view, onView }: Props) {
  return (
    <>
      <PageHeading title="Settings">Changes are saved right away.</PageHeading>
      <div className={cn("grid grid-cols-[minmax(0,1fr)] gap-7 pb-10", gutter)}>
        <Choices title="Theme">
          <Choice group="theme" name="Light" text="Always light." checked={theme === "light"} onChoose={() => onTheme("light")}>
            <WindowPicture look="light" />
          </Choice>
          <Choice group="theme" name="System default" text="The same as Windows." checked={theme === "system"} onChoose={() => onTheme("system")}>
            <WindowPicture look="light" />
            <WindowPicture look="dark" className="absolute [clip-path:polygon(58%_0,100%_0,100%_100%,42%_100%)]" />
          </Choice>
          <Choice group="theme" name="Dark" text="Always dark." checked={theme === "dark"} onChoose={() => onTheme("dark")}>
            <WindowPicture look="dark" />
          </Choice>
        </Choices>
        <Choices title="Show files as">
          <Choice group="view" name="List" text="One line for each file." checked={view === "list"} onChoose={() => onView("list")}>
            <ListPicture />
          </Choice>
          <Choice group="view" name="Tiles" text="A preview of every file." checked={view === "tiles"} onChoose={() => onView("tiles")}>
            <TilesPicture />
          </Choice>
        </Choices>
        <Updates />
      </div>
    </>
  );
}

function Choices({ title, children }: { title: string; children: ReactNode }) {
  return (
    <fieldset className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-3">
      <legend className="contents">
        <SectionLabel>{title}</SectionLabel>
      </legend>
      <div className="flex flex-wrap gap-6 rounded-xl border bg-card p-6">{children}</div>
    </fieldset>
  );
}

type ChoiceProps = { group: string; name: string; text: string; checked: boolean; onChoose: () => void; children: ReactNode };

function Choice({ group, name, text, checked, onChoose, children }: ChoiceProps) {
  return (
    <label className="relative block w-66 max-w-full cursor-pointer">
      <input type="radio" name={group} className="peer sr-only" checked={checked} onChange={onChoose} />
      <span
        aria-hidden
        className={cn(
          "relative grid h-38 place-items-center overflow-hidden rounded-xl border-2 bg-muted peer-focus-visible:ring-3 peer-focus-visible:ring-ring/60",
          checked ? "border-foreground" : "hover:border-foreground/35",
        )}
      >
        {children}
        {checked && (
          <span className="absolute top-2 right-2 grid size-5.5 place-items-center rounded-full bg-primary text-primary-foreground">
            <CheckIcon className="size-3.5" strokeWidth={2.5} />
          </span>
        )}
      </span>
      <span className="mt-3 block text-[0.9375rem] font-semibold">{name}</span>
      <span className="block text-[0.8125rem] text-muted-foreground">{text}</span>
    </label>
  );
}

function Updates() {
  const [version, setVersion] = useState<string>();
  useEffect(() => void getVersion().then(setVersion), []);

  return (
    <section className="grid grid-cols-[minmax(0,1fr)] gap-3">
      <SectionLabel>Updates</SectionLabel>
      <div className="flex items-center gap-3.5 rounded-xl border bg-card px-4 py-3">
        <Logo className="size-9 shrink-0" />
        <div className="min-w-0">
          <p className="text-sm font-semibold">2md {version}</p>
          <p className="text-[0.8125rem] text-muted-foreground">The version on this computer.</p>
        </div>
      </div>
      <SectionLabel className="mt-4">What is new</SectionLabel>
      <ul className="grid grid-cols-[minmax(0,1fr)] gap-1.5">
        {releases.map((release, index) => (
          <li key={release.version}>
            <Changes release={release} newest={index === 0} />
          </li>
        ))}
      </ul>
    </section>
  );
}

function Changes({ release, newest }: { release: Release; newest: boolean }) {
  return (
    <details open={newest} className="rounded-xl border bg-card">
      <summary className="flex cursor-pointer list-none items-center gap-3 rounded-xl px-4 py-3 font-semibold outline-none focus-visible:ring-3 focus-visible:ring-ring/60">
        <StatusDot className={cn(!newest && "bg-muted-foreground/70")} />
        {release.version}
      </summary>
      <div className="grid gap-4 border-t px-4 py-4">
        {release.groups.map(({ title, changes }) => (
          <div key={title} className="grid gap-2">
            <h3 className="text-xs font-bold tracking-wider text-muted-foreground uppercase">
              {title} <span className="ml-1.5 font-medium">{changes.length}</span>
            </h3>
            <ul className="grid list-disc gap-1.5 pl-5 text-sm marker:text-status">
              {changes.map((change) => (
                <li key={change}>{change}</li>
              ))}
            </ul>
          </div>
        ))}
      </div>
    </details>
  );
}

const bar = "h-1.5 rounded-full bg-muted-foreground";

/** A small window that keeps its colours in both themes. */
function WindowPicture({ look, className }: { look: "light" | "dark"; className?: string }) {
  const dark = look === "dark";
  const line = dark ? "bg-[#b3bed6]" : "bg-[#4a5672]";
  const panel = dark ? "bg-white/10" : "bg-white";
  return (
    <span className={cn("block h-[104px] w-[180px] overflow-hidden rounded-lg border", dark ? "bg-[#1b2745]" : "bg-[#e6edf9]", className)}>
      <span className={cn("flex h-5 items-center gap-1.5 px-2", dark ? "bg-white/10" : "bg-[#1b2436]/8")}>
        <span className="size-2.5 rounded-[3px] bg-[#ff6a4d]" />
        <span className={cn("h-1 w-7 rounded-full", line)} />
      </span>
      <span className="grid gap-1.5 p-2.5">
        <span className={cn("h-2 w-14 rounded-full", dark ? "bg-[#f4f6fb]" : "bg-[#1b2436]")} />
        {["w-16", "w-12", "w-20"].map((width) => (
          <span key={width} className={cn("flex h-4 items-center rounded-[4px] px-1.5", panel)}>
            <span className={cn("h-1 rounded-full", line, width)} />
          </span>
        ))}
      </span>
    </span>
  );
}

function ListPicture() {
  return (
    <span className="grid w-[200px] gap-1.5">
      {["w-20", "w-16", "w-24", "w-18"].map((width) => (
        <span key={width} className="flex h-[23px] items-center gap-2 rounded-md border bg-card px-2.5">
          <StatusDot />
          <span className={cn(bar, "max-w-full", width)} />
        </span>
      ))}
    </span>
  );
}

function TilesPicture() {
  return (
    <span className="grid w-[200px] grid-cols-3 gap-1.5">
      {["w-10", "w-8", "w-11", "w-9", "w-10", "w-7"].map((width, index) => (
        <span key={index} className="flex h-[54px] flex-col justify-between rounded-md border bg-card p-1.5">
          <span className="mx-auto grid h-[29px] w-[31px] content-center gap-1 rounded-[2px] bg-white px-1.5">
            <span className="h-0.5 bg-[#a9b4cc]" />
            <span className="h-0.5 w-4/5 bg-[#a9b4cc]" />
            <span className="h-0.5 bg-[#a9b4cc]" />
          </span>
          <span className={cn(bar, "max-w-full", width)} />
        </span>
      ))}
    </span>
  );
}
