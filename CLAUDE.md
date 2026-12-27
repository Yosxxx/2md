# 2md

Windows desktop app that turns documents into Markdown, for people (a window) and for AI apps (a local
MCP server). The goal: anything to clean `.md` that an AI can read cheaply, installed with one download
and connected with one click, for people who are not technical.

The app is called "2md", in lower case everywhere people see it. Rust crates cannot start
with a digit, so in code it is `twomd`.

## Architecture

```
src/          window: React 19, Tailwind 4, shadcn/ui (base-ui), Vite
  | Tauri commands (src/lib/api.ts <-> src-tauri/src/lib.rs)
src-tauri/    app: Rust, Tauri 2. Results, connecting AI apps, installer
  | starts 2md-helper.exe batch (JSON lines on stdin/stdout)
helper/       converter: Rust. liteparse, anydoc, calamine, htmd, PP-OCR, rmcp
  ^ starts 2md-helper.exe mcp
AI apps       Claude Desktop, Claude Code, Codex, Antigravity, VS Code (Copilot), Cursor
```

AI apps start the helper themselves, so the window does not have to be open. The app and the MCP server
share no settings: the server decides by itself which files it may read (`access.rs`).

### Where things are

| File | Job |
| --- | --- |
| `helper/src/convert.rs` | `convert_file`: one file to Markdown. Size limits, which reader gets which type, user-facing errors |
| `helper/src/pdf.rs` | PDFs with liteparse, and scans and pictures with PP-OCR |
| `helper/src/office.rs` | Word, PowerPoint, OpenDocument, RTF, EPUB with anydoc, and what it misses |
| `helper/src/sheets.rs` | Excel, OpenDocument sheets and CSV: exact values |
| `helper/src/html.rs` | Web pages with htmd, and our own tables |
| `helper/src/{text,email,archive}.rs` | Encodings and notebooks, Outlook emails, zip files and zip bombs |
| `helper/src/batch.rs` | Many files or folders for the window. The protocol is at the top |
| `helper/src/server.rs` | MCP tools `convert_to_markdown` and `find_files` |
| `helper/src/access.rs` | **Security:** which files AI apps may read |
| `helper/src/search.rs` | Walks folders, for `find_files` and for batches |
| `helper/src/tests.rs`, `helper/tests/files` | What every version must keep doing, and its files |
| `helper/tests/stress/` | Damaged files, and an AI app that does everything wrong |
| `src-tauri/src/ai_apps.rs` | Finds AI apps, adds and removes our entry in their settings |
| `src-tauri/src/helper.rs` | Runs `batch`, restarts after a crash, cancels |
| `src-tauri/src/results.rs` | Keeps converted text in memory, saves without overwriting |
| `src-tauri/src/dirs.rs` | Every folder the app touches, and the `TWOMD_HOME` override |
| `src-tauri/windows/hooks.nsh` | Installer steps: stop the helper, disconnect, reconnect |
| `src/lib/use-files.ts` | State of the Files page: queue, progress, files |
| `src/lib/app-behaviour.ts` | Double click protection, browser shortcuts switched off |
| `src/lib/preferences.ts` | Theme, and list or tiles. Kept in the `localStorage` of the window |
| `CHANGELOG.md`, `src/lib/changelog.ts` | What is new, shown under Settings |
| `src/components/{files-page,viewer,apps-page,settings-page}.tsx` | The screens |
| `src/components/{drop-screen,file-views}.tsx` | Parts of the Files page: nothing added yet, list and tiles |
| `src/components/{title-bar,page,document}.tsx` | Our own title bar with the tabs, headings and labels, Markdown as text |

`src/components/ui/` comes from shadcn. Add components with `npx shadcn@latest add NAME`.

## How it works

### Converting one file (`convert_file`)

1. Runs on a thread of its own with a large stack. A library that panics only ends this file.
2. Refuse what cannot work, with advice: folders, missing and empty files, audio and video, more than 512 MB, zip bombs.
3. The ending of the name picks the reader in `convert_bytes`. For Office files, what is inside counts more, because
   people rename files. Anything unknown that looks like plain text is taken as it is.
4. Text: UTF-16, UTF-8, the code page of this computer, then a guess by `chardetng`.
5. No text is an error. `tidy` removes double empty lines, not inside code.

Good to know:

- PDFs: liteparse finds spaces, headings, lists and tables. A page is only recognized when its text can only be seen
  (`pages_to_recognize`): a scan, or letters that make no words. Those pages are read in a second round and put in place
  of the others, so they never change a good page. If liteparse fails, the reader of anydoc gets a try.
- Scans: PP-OCRv6 "small" in `models/`, run by `onnxruntime.dll`. Both are only loaded for the first scan. It knows
  Latin letters, Chinese and Japanese. The models of liteparse itself may not be used: their licence forbids it.
- `onnxruntime.dll` reports how it is used unless `ORT_DISABLE_TELEMETRY` and `with_telemetry(false)` say no. Keep both.
- Word: `prepare_word` changes the file in memory before anydoc reads it: levels of "List Bullet 2", rows wrapped in a
  control, letters of symbol fonts, descriptions of pictures. If that fails, the untouched file is used.
- PowerPoint: each slide is read on its own, to number it. Shapes are sorted from top to bottom first.
- Excel: each sheet is `## Name` and a table. Empty rows and columns are dropped, the first row left is the heading, and
  hidden sheets are marked `(hidden)`. Percentages, money and leading zeros are shown as in Excel, but never rounded.
  Formulas show the value that was last saved. If calamine cannot read a file, anydoc does, which leaves out hidden parts.
- CSV: a `sep=;` line wins, otherwise the separator (`,` `;` tab `|`) that gives the most even columns.
- `finish` in `office.rs` removes marks for links inside a document, empty headings of tables, and empty lines in lists.
- Pictures are not in `DOCUMENTS`, because a folder can have thousands of photos. They work when picked directly.

### Converting in the window

```
drop or choose -> useFiles.add -> convert_files -> helper::convert -> 2md-helper.exe batch
list changes  <- Progress (found, started, reading, done, failed) <- Event <- one JSON line per step
```

- One helper process converts the whole batch, one file at a time. Files added meanwhile wait in the queue
  of `use-files.ts` and start as a new batch.
- The helper counts from 0 in each batch. `Results::reserve` turns that into ids that stay unique while the
  app is open.
- The full text stays in Rust memory. The window gets the first 700 characters for the tile, and loads the
  rest with `get_text` when the file is opened. Removing a file from the list frees its text. Closing the app loses all.
- If the helper crashes, or is silent for 10 minutes, that file fails and a new helper continues after it.
- Cancel stops the helper and empties the queue. Files that were already done stay.
- `save_all` never replaces a file: `report.md`, then `report (2).md`. `save_one` writes where the user
  said in the Windows dialog.
- A single converted file opens by itself. Converting a file again replaces the old one when it finishes.
- The line below the heading counts the files. Each file has its own bar while it is read: it slides while
  the helper works, and fills when the helper sends a `percent`, which it does for scans.
- Very long documents are cut in the viewer only. Copy and Save always use the whole text.

### The MCP server

Started as `2md-helper.exe mcp`. Apps that were connected by 0.1.0 also send `--settings FILE`, which is ignored. Both tools return plain text and are marked read-only.

| Tool | What it does |
| --- | --- |
| `find_files(name="")` | Lists documents in the user folder and on other drives, newest first. Every word must be in the file name. `*` and `?` must match the whole name, as in `*.pdf` |
| `convert_to_markdown(path, offset=0)` | One document. Long ones come in parts, and each part ends with the `offset` for the next |

- `path` is a full path or a `file:` link. Web links and links to other computers are refused.
- Reading on after the file has changed is an error, so two versions are never mixed.
- The last few results are kept, so reading in parts converts once. Two requests for the same file share
  one conversion.
- A cancelled request is abandoned, but its conversion runs on in the background.
- AI apps may read documents in the user folder and on other fixed or removable drives, without any setup. Refused:
  names that start with `.` or `$`, `AppData`, Windows and program folders (`PRIVATE`), and network drives.
- Folder walks skip the same places, junctions, and the `~$` files of Office.
- The descriptions of the tools are what the AI reads to choose one. Treat them as part of the product.

### Connecting AI apps

| App | Counts as installed when | We change |
| --- | --- | --- |
| Claude Desktop | One of its three folders has settings. Each profile is listed separately | `claude_desktop_config.json` |
| Claude Code | `claude` is on PATH, in `~\.local\bin` or in `%APPDATA%\npm` | Nothing directly: `claude mcp add` and `remove`, `--scope user` |
| Codex | `~\.codex` exists (or `CODEX_HOME`) | `config.toml`, table `mcp_servers` |
| Antigravity | `~\.gemini\antigravity`, `~\.gemini\config` or `%APPDATA%\Antigravity` exists | `~\.gemini\config\mcp_config.json` |
| VS Code (Copilot) | `~\.copilot` (or `COPILOT_HOME`) or `%APPDATA%\Code` exists | `~\.copilot\mcp-config.json`, with `type` and `tools` added |
| Cursor | `~\.cursor` exists | `~\.cursor\mcp.json` |

- Claude Code's status is read from its own file: `.claude.json`, or the older `.config.json` if that exists.
- The status is `connected`, `outdated` (our entry starts another program, such as an old install),
  `notConnected` or `unreadable`. It compares only the program path, not the arguments.
- After connecting, the settings are read again. If our entry is not there, the user sees an error.
- Connecting again keeps what the user added to our entry, such as `env`. Not for Claude Code, where the old
  entry is removed first.

### Files the app writes

| File | What for |
| --- | --- |
| `~\.2md\reconnect.json` | Apps to connect again after an update. Ignored when older than an hour |
| `<settings file>.bak-2md` | The settings of an AI app before our last change. Removed by the uninstaller |

### Installer

NSIS, for the current user only. `hooks.nsh` calls our own program, which then opens no window
(`run_setup_step`):

- Before installing: stop every `2md-helper.exe`, because Windows cannot replace a running program.
- After installing: `2md.exe --reconnect`.
- Before uninstalling: `--disconnect-all`, with `--forget` when the user also wants the app data deleted.

### Limits

| Limit | Value | Where |
| --- | --- | --- |
| Files in one batch | 1,000 | `batch.rs` |
| Looking through folders | 20 s for a batch, 10 s for `find_files` | `batch.rs`, `search.rs` |
| Silence before a file is skipped | 10 min | `helper.rs` |
| One file, one part inside a zip or Office file | 512 MB | `convert.rs`, `archive.rs` |
| Everything inside a zip or Office file | 1 GB | `archive.rs` |
| Zip bomb | one part over 10 MB and 100 times its packed size | `archive.rs` |
| Zip files inside each other | 3 | `archive.rs` |
| Picture | 200 million pixels | `pdf.rs` |
| One part for an AI app | 60,000 characters | `server.rs` |
| MCP requests at once, results kept | 4, 4 | `server.rs` |
| `find_files` results | 50 | `search.rs` |
| Shown in the viewer | 60,000 characters formatted, 200,000 as Markdown | `viewer.tsx` |
| Waiting for the `claude` command | 30 s | `ai_apps.rs` |

## Commands

Run from the project folder, in PowerShell.

```powershell
npm install
npm run helper                                 # build helper/ into src-tauri/helper
npm run tauri dev                              # run the app
npx tauri build --debug --no-bundle            # quick test build: src-tauri/target/debug/2md.exe
npm run tauri build                            # installer: src-tauri/target/release/bundle/nsis/

cargo test --profile quick --manifest-path helper\Cargo.toml
python helper\tests\stress\files.py src-tauri\helper\2md-helper.exe FOLDER_WITH_DOCUMENTS 400
python helper\tests\stress\server.py src-tauri\helper\2md-helper.exe helper\tests\files
cargo test --lib --manifest-path src-tauri\Cargo.toml
npx tsc --noEmit

src-tauri\helper\2md-helper.exe convert FILE            # one file
npm run licenses                               # after changing a library
```

- `npm run helper` downloads the models, ONNX Runtime and PDFium once, and checks their fingerprints. Run it before the
  first build of the app, because Tauri needs `src-tauri/helper` to exist, and **again after every change in `helper/`**.
- The tests use the libraries and models in `src-tauri/helper`. The profile `quick` links in half a minute, `release` in
  about three.
- `ort` must stay on the version that `oar-ocr` was written for, and `liteparse` is pinned: a new one can change what
  comes out. After updating one, compare the results of many real documents.
- The stress tests need Python, but nothing that is shipped does.

## Rules that must not break

### Privacy and safety
- Files stay on the computer. Never add a converter that contacts the internet.
- The MCP server never reads private places (`is_private`), and answers the same whether a private file exists or not. Every
  path goes through `check_allowed`, which follows links first. Network paths are compared as text before
  anything touches them. Folder walks skip junctions. Any change here needs tests that try to get out.
- MCP tools only read. They never write files.
- Documents are untrusted: the viewer skips HTML, does not open links and does not load pictures.

- Never show the name of the user folder: people share pictures of their screen. Use `hideUser`. Copied text keeps it.
- Builds to share are made with `npm run tauri build`. It keeps the name of the user folder on this computer out of the
  program, and stops when it finds it. `npx tauri build` does not.

### Settings of other apps
- Never damage them. Back up first, write in one step (`files::write_atomic`), keep all other values and
  their order, and refuse to touch a file that cannot be parsed.
- Claude Code changes its own settings while it runs, so use its `claude mcp` command, not the file.
- Our entry is called `2md-desktop`, because a name as short as `2md` could belong to another MCP server.
- Claude Desktop has used three locations. See `desktop_folders` for the order.

### Converting
- Values must stay exact: leading zeros, long ID numbers, amounts, the text "NA".
- One bad file never stops the others.
- Return a `Problem`. Its text is shown to users and AI apps, so use plain words, say what to do, and leave out technical
  details and the file name (the list already shows it).
- Nothing but results may reach stdout in `batch` and `mcp`.

### Window
- For people who are not technical: simple words, one clear main action, no jargon.
- shadcn components and theme colours. Light and dark come from Settings or from Windows: use the `dark:` variant and never
  `prefers-color-scheme`, which only knows about Windows.
- The design is in FigCraft: `2md.figcraft`, with the pages "Foundations + Logo" and "Page". Change it there first.
- The glass is the wallpaper, blurred by us (`glass.tsx`, `wallpaper.rs`). Do not use `acrylic` of Windows: it is plain grey
  on some computers and whenever the window is not in front. `evenOut` gives any picture visible shapes, `bg-glass` tints
  it, and `frost` adds the grain and haze. Check text over a white and a black wallpaper after changing these.
- `card`, `muted` and `border` are see-through. Never put those three on something that must hide what is below it.
- Coral (`brand`) is a small accent, never an error. Errors are `destructive`, which is redder on purpose.
- The title bar is ours (`decorations: false`). Its buttons need the permissions in `capabilities/default.json`.
- All pages stay mounted while hidden, so nothing is lost when switching.
- Must work at 720x480, with 200% text size, and by keyboard only.

## How to add things

**A file type**
1. Add it to `convert_bytes` in `convert.rs`.
2. Add it to `DOCUMENTS` in `search.rs`. Otherwise it only works when picked directly, and folders skip it.
   This is the case for `.log` today.
3. Name it in the description of `convert_to_markdown` and, if people would look for it, in `DropScreen`.
4. Add a test, then run `npm run helper`.

**An AI app:** add it to `find_others` in `ai_apps.rs`. `Found::json` is enough when the app has an `mcpServers`
list in a JSON file. Get every folder from `dirs.rs`, so `TWOMD_HOME` keeps working. Then add the name to
the README and to the "No AI apps were found" text in `apps-page.tsx`.

**A command for the window:** write it in `lib.rs`, add it to `generate_handler!`, then to `api.ts`. Slow work goes
through `blocking`. Errors are a `String` that the user sees. Our own commands need no entry in
`capabilities/`, but using a Tauri plugin from the window does.

**A new logo:** change `app-icon.svg`, then run `npx tauri icon app-icon.svg`. The thin light edge keeps the navy tile
visible on a dark taskbar.

**Pictures in the README** (`docs/images/`): take them again when the window changes, with made-up files only.

**A new version:** change the number in `package.json`, `tauri.conf.json`, `Cargo.toml` and
`helper/Cargo.toml`. Then add it at the top of `CHANGELOG.md`, which people read under Settings.

## Windows traps we already hit

- A thread waiting in a read on stdin blocks other threads from loading DLLs. `batch.rs` uses
  `PeekNamedPipe` to notice that the app has closed.
- `os.walk` follows junctions, even with `followlinks=False`.
- `fs::copy` also copies the hidden and read-only flags, which made later backups fail.
- Packaged apps such as Claude Desktop see a private copy of AppData. That is why our settings are in the
  user profile.
- Installing an update removes the old version first, which disconnects every app. `--disconnect-all`
  writes `reconnect.json`, and the installer then runs `--reconnect`.
- A program that needs `msvcp140.dll` does not start on a computer without Visual C++, so `npm run helper` copies it along.
- Windows does not replace a program that runs, but it can be renamed. `npm run tauri` does that with the helper of a
  test build, which an AI app may be using.

## Testing the real window

**Always set `TWOMD_HOME` to an empty test folder.** Without it, Connect changes the real settings of the
AI apps on this computer.

WebView2 can be driven by Playwright: start the app with
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`, then use `connectOverCDP`. Emit the
event `tauri://drag-drop` with `{ paths, position }` to act like a real drop. Native file and folder
windows cannot be driven this way.

Close the test window normally. A killed app can leave `msedgewebview2.exe` running with the debugging port, and
then the next start fails with "The requested resource is in use" (0x800700AA). `TWOMD_HOME` does not move the
data folder of WebView2, `%LOCALAPPDATA%\app.2md.desktop`.

Every fixed bug gets a test. For larger changes, run QA with subagents that try to break the app, give them
marked screenshots as evidence to collect, fix what they find, and repeat.

## Git

Every version goes through the same steps, and then the next one starts:

1. Branch off `development`, for example `feat/pdf-liteparse`.
2. Pull request into `development`. Test it, merge it, delete the branch.
3. Pull request from `development` into `main`. Merge it only when the user says so.
4. Tag the merge on `main`, for example `v0.2.0`.

- Assign the user (`Yosxxx`) to every pull request. End every commit, merges too, with the `Co-Authored-By` line of the
  Claude model that worked on it.
- Merge with a merge commit, never squash, so each feature keeps its own commit.
- `main` is for finished versions. Everything is public, so push only what builds and passes its tests.
- One commit per feature or fix, with a `feat:`, `fix:`, `docs:` or `chore:` prefix.
- Versions follow semantic versioning. Below 1.0.0, a new feature or a big change raises the middle number and a fix the
  last one. 1.0.0 is the first version that is finished, tested and signed.
- The last version with Tauri must be tagged on `main` before the work on GPUI starts.
- Do not commit build output, `src-tauri/helper/` or `qa-report/`.

## Plan

Core features come first, the new window last.

1. 0.2.0: PDFs with liteparse, and nothing to set up before AI apps can read documents.
2. 0.3.0: the converter in Rust, without Python. Better Word, PowerPoint and Excel, and reading scans. The last version
   with Tauri.
3. 0.4.0: the window in GPUI, without Tauri. It must look the same as the Tauri window: layout, colours, glass, light and
   dark, list and tiles. Compare screenshots of both, side by side, before Tauri is removed.
4. 1.0.0: everything tested, and a signed installer.

## Not done yet

- PDFs: about 1 in 20 tables comes out split or in the wrong place, and small headings can be missed (60 generated reports:
  81 of 85 tables, 153 of 179 headings).
- QA round 2. Round 1 found 55 problems, all with a fix, but 20 fixes are not confirmed by a tester. The report
  is in `qa-report/index.html`, on this computer only.
- Audio and video. Handwriting, and scans in languages that PP-OCR does not know, such as Korean, Russian and Arabic.
- The installer has not been run, and is not signed, so Windows may show a warning.
- No real chat has been tried in any of the AI apps. Cursor's settings location is not confirmed by its
  own documentation.
- Settings shows the version and `CHANGELOG.md`, but cannot look for a newer version: there is no place yet where
  versions are published.
- Windows only.
- PDF tools such as merge and split are an idea for later, after the main app is solid.

## Licences

`npm run licenses` gathers the texts of all libraries. Keep `LICENSES/` complete, and do not use the names or logos of Microsoft or Anthropic
as if this were their product.
