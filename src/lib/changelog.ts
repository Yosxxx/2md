import text from "../../CHANGELOG.md?raw";

export type Release = { version: string; groups: { title: string; changes: string[] }[] };

/** Reads the three kinds of lines in CHANGELOG.md: `## version`, `### New` and `- change`. */
function parse(text: string) {
  const releases: Release[] = [];
  for (const line of text.split(/\r?\n/)) {
    const [, mark, rest] = line.match(/^(##|###|-) (.+)$/) ?? [];
    if (mark === "##") releases.push({ version: rest, groups: [] });
    else if (mark === "###") releases.at(-1)?.groups.push({ title: rest, changes: [] });
    else if (mark === "-") releases.at(-1)?.groups.at(-1)?.changes.push(rest);
  }
  return releases;
}

export const releases = parse(text);
