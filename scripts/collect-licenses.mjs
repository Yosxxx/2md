// `npm run licenses`. Gathers the licence texts of everything we ship into LICENSES/.
import { spawnSync } from "node:child_process";
import { copyFileSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const out = join(root, "LICENSES");
const LICENSE = /^(licen[cs]e|copying|notice|unlicense|authors)/i;

const packages = new Map();
for (const project of ["helper", "src-tauri"]) {
  const run = spawnSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"], {
    cwd: join(root, project),
    encoding: "utf8",
    maxBuffer: 1e9,
  });
  if (run.status !== 0) throw new Error(run.stderr);
  const { packages: all, resolve } = JSON.parse(run.stdout);
  // Only what ends up in the program: not what is needed for tests.
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]));
  const used = new Set();
  const visit = (id) => {
    if (used.has(id)) return;
    used.add(id);
    for (const { pkg, dep_kinds } of nodes.get(id).deps) if (dep_kinds.some(({ kind }) => kind !== "dev")) visit(pkg);
  };
  visit(resolve.root);
  for (const item of all) if (used.has(item.id) && item.source) packages.set(`${item.name} ${item.version}`, item);
}

// The same text is often used by many packages, so it is written once.
const texts = new Map();
const without = [];
for (const [name, item] of [...packages].sort(([one], [other]) => one.localeCompare(other))) {
  const folder = dirname(item.manifest_path);
  const files = readdirSync(folder, { withFileTypes: true }).filter((file) => file.isFile() && LICENSE.test(file.name));
  const title = `${name} (${item.license ?? "see its text"})`;
  if (files.length === 0) without.push(`${title} ${item.repository ?? ""}`);
  for (const file of files) {
    const text = readFileSync(join(folder, file.name), "utf8").replace(/\r\n/g, "\n").trim();
    texts.set(text, [...(texts.get(text) ?? []), title]);
  }
}
const line = "=".repeat(78);
const parts = [...texts].map(([text, names]) => `${line}\n${names.join("\n")}\n${line}\n\n${text}`);
parts.push(`${line}\nPackages without a licence text of their own. The licence is named in brackets.\n${line}\n\n${without.join("\n")}`);
writeFileSync(join(out, "rust-packages.txt"), `${parts.join("\n\n\n")}\n`);
copyFileSync(join(root, "node_modules/@fontsource-variable/geist/LICENSE"), join(out, "geist-font-OFL.txt"));
const runtime = join(root, "helper", "models", "onnxruntime-win-x64-1.31.1");
const notices = ["LICENSE", "ThirdPartyNotices.txt"].map((name) => readFileSync(join(runtime, name), "utf8"));
writeFileSync(join(out, "onnxruntime-MIT.txt"), notices.join("\n\n"));
// Made by `npm run helper`.
const cache = join(process.env.PUBLIC, "2md-build", "pdfium-rs");
const pdfium = readdirSync(cache, { recursive: true }).filter((name) => /licenses[\\/][^\\/]+$|pdfium-win-x64[\\/]LICENSE$/.test(name));
writeFileSync(join(out, "pdfium.txt"), pdfium.map((name) => `${line}\n${name.split(/[\\/]/).at(-1)}\n${line}\n\n${readFileSync(join(cache, name), "utf8")}`).join("\n\n"));
console.log(`${packages.size} packages, ${without.length} without a licence text`);
