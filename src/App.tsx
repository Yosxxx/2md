import { useEffect, useState } from "react";
import { toast } from "sonner";
import { ClaudeTab } from "@/components/claude-tab";
import { ConvertTab } from "@/components/convert-tab";
import { Toaster } from "@/components/ui/sonner";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { onFileDrop } from "@/lib/api";
import { useConverter } from "@/lib/use-converter";

export function App() {
  const [tab, setTab] = useState("convert");
  const [dragging, setDragging] = useState(false);
  const converter = useConverter();
  const { convert } = converter;

  useEffect(
    () =>
      onFileDrop({
        hover: setDragging,
        drop: (paths) => {
          if (paths.length > 1) toast.info("One file at a time. Opening the first one.");
          setTab("convert");
          void convert(paths[0]);
        },
      }),
    [convert],
  );

  return (
    <>
      <Tabs value={tab} onValueChange={setTab} className="h-screen gap-0">
        <header className="flex justify-center border-b py-3">
          <TabsList>
            <TabsTrigger value="convert" className="px-4">
              Convert a file
            </TabsTrigger>
            <TabsTrigger value="claude" className="px-4">
              Use with Claude
            </TabsTrigger>
          </TabsList>
        </header>
        <TabsContent value="convert" className="min-h-0">
          <ConvertTab converter={converter} dragging={dragging} />
        </TabsContent>
        <TabsContent value="claude" className="min-h-0 overflow-y-auto">
          <ClaudeTab />
        </TabsContent>
      </Tabs>
      <Toaster position="bottom-center" />
    </>
  );
}
