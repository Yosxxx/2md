import { memo } from "react";
import Markdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { cn } from "@/lib/utils";

// A document can contain anything, so links do not open and pictures are not loaded.
const components: Components = {
  a: ({ children, href }) => (
    <span title={href} className="underline decoration-current/40 underline-offset-2">
      {children}
    </span>
  ),
  img: ({ alt }) => <span className="italic opacity-75">[Picture{alt ? `: ${alt}` : ""}]</span>,
  table: ({ children }) => (
    <div className="overflow-x-auto">
      <table>{children}</table>
    </div>
  ),
};

/** Markdown as formatted text. */
export const Document = memo(function Document({ text, className }: { text: string; className?: string }) {
  return (
    <article className={cn("prose prose-sm prose-slate wrap-anywhere", className)}>
      <Markdown remarkPlugins={[remarkGfm]} components={components} skipHtml>
        {text}
      </Markdown>
    </article>
  );
});
