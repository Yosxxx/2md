// `npm run tauri`. For `build` it also keeps the name of the user folder on this computer out of the program:
// Rust writes the full path of every source file into it.
import { spawnSync } from "node:child_process";
import { closeSync, copyFileSync, existsSync, openSync, readdirSync, readFileSync, renameSync, rmSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url)).replace(/[\\/]$/, "");
const args = process.argv.slice(2);
const building = args[0] === "build";
const env = { ...process.env };

if (building) {
  // The last one that fits is used, and this project may be inside the user folder.
  const flags = [`--remap-path-prefix=${homedir()}=home`, `--remap-path-prefix=${root}=2md`, "-Clink-arg=/PDBALTPATH:%_PDB%"];
  env.CARGO_ENCODED_RUSTFLAGS = flags.join("\x1f");
}

// An AI app may be running the helper of the last test build. Windows does not replace a program that runs, but it can
// be renamed. A copy takes its place, which the build can replace. The AI app gets the new one when it starts again.
for (const kind of ["debug", "release"]) {
  const folder = join(env.CARGO_TARGET_DIR ?? join(root, "src-tauri", "target"), kind, "helper");
  for (const name of existsSync(folder) ? readdirSync(folder) : []) {
    const file = join(folder, name);
    if (/\.old\d+$/.test(name)) {
      try {
        rmSync(file);
      } catch {
        // Still in use.
      }
    } else if (/\.(exe|dll)$/.test(name)) {
      try {
        closeSync(openSync(file, "r+"));
      } catch {
        const old = `${file}.old${Date.now()}`;
        renameSync(file, old);
        copyFileSync(old, file);
      }
    }
  }
}

const cli = join(root, "node_modules", "@tauri-apps", "cli", "tauri.js");
const { status } = spawnSync(process.execPath, [cli, ...args], { stdio: "inherit", env });
if (status !== 0) process.exit(status ?? 1);

if (building) {
  const target = env.CARGO_TARGET_DIR ?? join(root, "src-tauri", "target");
  const program = join(target, args.includes("--debug") ? "debug" : "release", "2md.exe");
  const found = [program, join(root, "src-tauri", "helper", "2md-helper.exe")].filter((file) => {
    const bytes = readFileSync(file);
    const paths = [homedir(), homedir().replaceAll("\\", "/"), homedir().replaceAll("\\", "\\\\")];
    return paths.some((path) => bytes.includes(path) || bytes.includes(Buffer.from(path, "utf16le")));
  });
  if (found.length > 0) {
    console.error(`\nDo not share this build. It contains the name of your user folder:\n${found.join("\n")}`);
    process.exit(1);
  }
}
