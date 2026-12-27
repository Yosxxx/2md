// `npm start` builds the app and runs it. `npm run app` only builds it.
// `npm run installer` builds the installer, for sharing. That keeps the name of the user folder on this computer out of
// the program, because Rust writes the full path of every source file into it.
// It can be signed in two ways:
// - On GitHub by SignPath, see .github/workflows/installer.yml. Our programs are in target/release/to-sign. When they come
//   back, TWOMD_SIGNED is their folder, and the installer is made again around them.
// - On this computer: TWOMD_SIGN is what comes after `signtool sign` to choose a certificate, such as `/sha1 FINGERPRINT`.
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, copyFileSync, cpSync, existsSync, mkdirSync, openSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url)).replace(/[\\/]$/, "");
const app = join(root, "app");
const helper = join(app, "helper");
const mode = process.argv[2] ?? "build";
const sharing = mode === "installer";

const fail = (message) => {
  console.error(`\n${message}`);
  process.exit(1);
};
if (!existsSync(join(helper, "2md-helper.exe"))) fail("Build the converter first: npm run helper");
// Our three programs, back from being signed. Then nothing is built again, and they go into the installer.
const signed = sharing && process.env.TWOMD_SIGNED;
const OURS = ["2md.exe", "2md-helper.exe", "uninstall.exe"];
for (const name of signed ? OURS : []) if (!existsSync(join(signed, name))) fail(`${name} is missing in ${signed}`);

const env = { ...process.env };
if (sharing) {
  // The last one that fits is used, and this project may be inside the user folder.
  const flags = [`--remap-path-prefix=${homedir()}=home`, `--remap-path-prefix=${root}=2md`, "-Clink-arg=/PDBALTPATH:%_PDB%"];
  env.CARGO_ENCODED_RUSTFLAGS = flags.join("\x1f");
}
const profile = sharing ? "release" : "quick";
if (!signed && spawnSync("cargo", ["build", "--profile", profile, "--locked"], { cwd: app, env, stdio: "inherit" }).status !== 0) {
  fail("Building the app failed.");
}
const target = join(env.CARGO_TARGET_DIR ?? join(app, "target"), profile);
const program = join(signed || target, "2md.exe");

if (!sharing) {
  // An AI app may be running the helper of the last test build. Windows does not replace a program that runs, but it can
  // be renamed. The AI app gets the new one when it starts again.
  const place = join(target, "helper");
  mkdirSync(join(place, "models"), { recursive: true });
  for (const name of readdirSync(place).filter((name) => /\.old\d+$/.test(name))) {
    try {
      rmSync(join(place, name));
    } catch {
      // Still in use.
    }
  }
  for (const name of readdirSync(helper, { recursive: true })) {
    const [from, to] = [join(helper, name), join(place, name)];
    if (statSync(from).isDirectory()) continue;
    if (existsSync(to)) {
      if (statSync(to).size === statSync(from).size && statSync(to).mtimeMs >= statSync(from).mtimeMs) continue;
      try {
        closeSync(openSync(to, "r+"));
      } catch {
        renameSync(to, `${to}.old${Date.now()}`);
      }
    }
    copyFileSync(from, to);
  }
  console.log(`Built ${program}`);
  if (mode === "run") spawn(program, { detached: true, stdio: "ignore" }).unref();
  process.exit(0);
}

const found = [program, join(helper, "2md-helper.exe")].filter((file) => {
  const bytes = readFileSync(file);
  const paths = [homedir(), homedir().replaceAll("\\", "/"), homedir().replaceAll("\\", "\\\\")];
  return paths.some((path) => bytes.includes(path) || bytes.includes(Buffer.from(path, "utf16le")));
});
if (found.length > 0) fail(`Do not share this build. It contains the name of your user folder:\n${found.join("\n")}`);
if (readFileSync(program).includes("GPUI_KIT_DRIVER")) fail("Do not share this build. Other programs could control its window.");

// The certificate never comes near this project: signtool gets it from Windows, or from the program of who issued it.
const signing = process.env.TWOMD_SIGN?.trim();
const signtool = () => {
  const kits = join(process.env["ProgramFiles(x86)"], "Windows Kits", "10", "bin");
  const versions = existsSync(kits) ? readdirSync(kits).filter((name) => name.startsWith("10.")).sort((a, b) => a.localeCompare(b, "en", { numeric: true })) : [];
  return versions.reverse().map((name) => join(kits, name, "x64", "signtool.exe")).find(existsSync) ?? fail("signtool was not found. Install the Windows SDK.");
};
// The time comes from a server, which only gets a fingerprint. Without it, the signature ends with the certificate.
const command = signing && `"${signtool()}" sign /q ${signing} /fd sha256 /tr ${process.env.TWOMD_SIGN_TIME ?? "http://timestamp.digicert.com"} /td sha256 /d 2md`;
const sign = (...files) => {
  if (!command) return;
  const names = files.map((file) => `"${file}"`).join(" ");
  if (spawnSync(`${command} ${names}`, { shell: true, stdio: "inherit" }).status !== 0) fail(`Signing failed: ${names}`);
};

// NSIS makes the installer. It is downloaded once.
const NSIS = "nsis-3.13";
const NSIS_FINGERPRINT = "ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8";
const tools = join(root, "installer", "tools");
const maker = join(tools, NSIS, "makensis.exe");
if (!existsSync(maker)) {
  mkdirSync(tools, { recursive: true });
  const url = `https://github.com/tauri-apps/binary-releases/releases/download/${NSIS}/${NSIS}.zip`;
  console.log(`Downloading ${url}`);
  const answer = await fetch(url);
  if (!answer.ok) fail(`The download failed: ${answer.status}`);
  const bytes = Buffer.from(await answer.arrayBuffer());
  if (createHash("sha256").update(bytes).digest("hex") !== NSIS_FINGERPRINT) fail("This is not the file that was expected.");
  writeFileSync(join(tools, `${NSIS}.zip`), bytes);
  // tar of Windows, which also reads zip files.
  if (spawnSync(join(process.env.SystemRoot, "System32", "tar.exe"), ["-xf", `${NSIS}.zip`], { cwd: tools, stdio: "inherit" }).status !== 0) fail("Unpacking failed.");
}

// Everything that goes next to the program.
const files = join(target, "installer");
rmSync(files, { recursive: true, force: true });
cpSync(helper, join(files, "helper"), { recursive: true });
cpSync(join(root, "LICENSES"), join(files, "licenses"), { recursive: true });
copyFileSync(join(root, "LICENSE"), join(files, "licenses", "2md-MIT.txt"));
if (signed) copyFileSync(join(signed, "2md-helper.exe"), join(files, "helper", "2md-helper.exe"));
// Only our own programs. The libraries belong to others, and those of Microsoft are signed already.
const packed = join(files, "2md.exe");
copyFileSync(program, packed);
sign(packed, join(files, "helper", "2md-helper.exe"));
const version = /^version = "(.+)"/m.exec(readFileSync(join(app, "Cargo.toml"), "utf8"))[1];
const out = join(target, `2md_${version}_x64-setup.exe`);
const defines = { VERSION: version, PROGRAM: packed, FILES: files, ICON: join(app, "assets", "icon.ico"), OUT: out };
// The uninstaller only exists while NSIS works. So NSIS signs it, or keeps a copy to be signed, or takes the signed one.
const parts = join(target, "to-sign");
rmSync(parts, { recursive: true, force: true });
if (command) {
  defines.UNINSTALLER = `${command} "%1"`;
} else if (signed) {
  defines.UNINSTALLER = `cmd /c copy /y "${join(resolve(signed), "uninstall.exe")}" "%1" >nul`;
} else {
  mkdirSync(parts);
  copyFileSync(packed, join(parts, "2md.exe"));
  copyFileSync(join(files, "helper", "2md-helper.exe"), join(parts, "2md-helper.exe"));
  defines.UNINSTALLER = `cmd /c copy /y "%1" "${join(parts, "uninstall.exe")}" >nul`;
}
const args = ["/V2", "/WX", ...Object.entries(defines).map(([name, value]) => `/D${name}=${value}`), join(root, "installer", "2md.nsi")];
if (spawnSync(maker, args, { cwd: dirname(maker), stdio: "inherit" }).status !== 0) fail("Making the installer failed.");
sign(out);
console.log(`Installer ready: ${out} (${Math.round(statSync(out).size / 1e6)} MB${command || signed ? "" : ", not signed"})`);
