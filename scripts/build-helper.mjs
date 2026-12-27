// `npm run helper`. Builds the converter into src-tauri/helper, where the installer picks it up.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url)).replace(/[\\/]$/, "");
const helper = join(root, "helper");
const models = join(helper, "models");
const target = join(root, "src-tauri", "helper");

// PP-OCRv6 "small" by PaddlePaddle, Apache 2.0. The fingerprints are the ones that the oar-ocr library publishes.
const MODELS = [
  ["find.onnx", "pp-ocrv6_small_det.onnx", "d73e0058b7a8086bbd57f3d10b8bcd4ff95363f67e06e2762b5e814fe9c9410e"],
  ["read.onnx", "pp-ocrv6_small_rec.onnx", "5435fd747c9e0efe15a96d0b378d5bd157e9492ed8fd80edf08f30d02fa24634"],
  ["letters.txt", "ppocrv6_dict.txt", "b5f2bfe2bdd9448429e3e82b51c789775d9b42f2403d082b00662eb77e401c5d"],
];

// Microsoft's library that runs the models, MIT.
const RUNTIME = "onnxruntime-win-x64-1.31.1";
const RUNTIME_FINGERPRINT = "5869e26bb25314375f2d5ef1877e3ea06b1543d6c710e6e4a1ec2f7177ab4b2c";
// It needs these files of Visual C++, which not every computer has. They come with the build tools.
const VISUAL_C = ["msvcp140.dll", "msvcp140_1.dll", "vcruntime140.dll", "vcruntime140_1.dll"];

const fail = (message) => {
  console.error(`\n${message}`);
  process.exit(1);
};
const fingerprint = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");

mkdirSync(models, { recursive: true });
/** Downloads a file once, and only accepts the one that is expected. */
async function download(file, url, wanted) {
  if (existsSync(file) && fingerprint(file) === wanted) return;
  console.log(`Downloading ${url}`);
  const answer = await fetch(url);
  if (!answer.ok) fail(`The download failed: ${answer.status}`);
  writeFileSync(file, Buffer.from(await answer.arrayBuffer()));
  if (fingerprint(file) !== wanted) fail("This is not the file that was expected.");
}
for (const [name, source, wanted] of MODELS) {
  await download(join(models, name), `https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=${source}`, wanted);
}
const archive = join(models, `${RUNTIME}.zip`);
await download(archive, `https://github.com/microsoft/onnxruntime/releases/download/v1.31.1/${RUNTIME}.zip`, RUNTIME_FINGERPRINT);
// tar of Windows, which also reads zip files.
const tar = join(process.env.SystemRoot, "System32", "tar.exe");
if (spawnSync(tar, ["-xf", archive, "-C", models], { stdio: "inherit" }).status !== 0) fail("Unpacking failed.");

const studio = join(process.env["ProgramFiles(x86)"], "Microsoft Visual Studio", "Installer", "vswhere.exe");
const { stdout } = spawnSync(studio, ["-products", "*", "-latest", "-find", "VC\\Redist\\MSVC\\*\\x64\\*.CRT\\msvcp140.dll"], { encoding: "utf8" });
const visualC = stdout?.trim().split(/\r?\n/).at(-1);
if (!visualC) fail("The Visual C++ build tools were not found.");

// Rust and the PDF library write full paths into the program. Keep the name of the user folder out of them.
const shared = join(process.env.PUBLIC, "2md-build");
const flags = [`--remap-path-prefix=${homedir()}=home`, `--remap-path-prefix=${root}=2md`, "-Clink-arg=/PDBALTPATH:%_PDB%"];
const env = { ...process.env, LOCALAPPDATA: shared, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") };
const built = spawnSync("cargo", ["build", "--release", "--locked"], { cwd: helper, env, stdio: "inherit" });
if (built.status !== 0) fail("Building the converter failed.");

const find = (folder) => readdirSync(folder, { recursive: true }).map((name) => join(folder, name)).find((name) => name.endsWith("pdfium.dll"));
const program = join(process.env.CARGO_TARGET_DIR ?? join(helper, "target"), "release", "2md-helper.exe");
rmSync(target, { recursive: true, force: true });
mkdirSync(join(target, "models"), { recursive: true });
// Error texts of libraries in C still have the path of their source in them. Nothing opens these paths, so the name of the
// user folder can be crossed out. The length must stay the same.
const bytes = readFileSync(program);
const crossedOut = join(dirname(homedir()), basename(homedir()).replace(/./gu, (letter) => "x".repeat(Buffer.byteLength(letter))));
for (const encoding of ["utf8", "utf16le"]) {
  const user = Buffer.from(homedir(), encoding);
  const hidden = Buffer.from(crossedOut, encoding).subarray(0, user.length);
  for (let place = bytes.indexOf(user); place >= 0; place = bytes.indexOf(user, place)) hidden.copy(bytes, place);
}
writeFileSync(join(target, "2md-helper.exe"), bytes);
copyFileSync(find(join(shared, "pdfium-rs")), join(target, "pdfium.dll"));
copyFileSync(join(models, RUNTIME, "lib", "onnxruntime.dll"), join(target, "onnxruntime.dll"));
for (const name of VISUAL_C) copyFileSync(join(dirname(visualC), name), join(target, name));
for (const [name] of MODELS) copyFileSync(join(models, name), join(target, "models", name));

// The real program, with one file of each kind.
const samples = join(helper, "tests", "files");
for (const name of readdirSync(samples)) {
  const { status, stderr } = spawnSync(join(target, "2md-helper.exe"), ["convert", join(samples, name)], { encoding: "utf8" });
  if (status !== 0) fail(`The converter does not work with ${name}: ${stderr}`);
}
for (const path of [homedir(), homedir().replaceAll("\\", "/"), homedir().replaceAll("\\", "\\\\")]) {
  if (bytes.includes(path) || bytes.includes(Buffer.from(path, "utf16le"))) fail("The converter contains the name of your user folder. Do not share it.");
}
const size = readdirSync(target, { recursive: true }).reduce((sum, name) => sum + statSync(join(target, name)).size, 0);
console.log(`Helper ready: ${Math.round(size / 1e6)} MB`);
