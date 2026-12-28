# 2md

Windows desktop app that turns documents into Markdown, for people (a window) and for AI apps (a local
MCP server). The goal: anything to clean `.md` that an AI can read cheaply, installed with one download
and connected with one click, for people who are not technical.

The app is called "2md", in lower case everywhere people see it. Rust crates cannot start
with a digit, so in code it is `twomd`.

## Architecture

```
app/          window and app: Rust, GPUI. Results, connecting AI apps, settings
  | starts 2md-helper.exe batch (JSON lines on stdin/stdout)
helper/       converter: Rust. liteparse, anydoc, calamine, htmd, PP-OCR, rmcp
  ^ starts 2md-helper.exe mcp
AI apps       Claude Desktop, Claude Code, Codex, Antigravity, VS Code (Copilot), Cursor
installer/    2md.nsi, for NSIS
.github/      tests and builds the installer on GitHub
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
| `app/src/shell.rs` | The state of the window: queue, progress, files, open document, messages, AI apps |
| `app/src/{pages,files_page,apps_page,settings_page}.rs` | How it looks: title bar and glass, and each page |
| `app/src/{widgets,ringed,lazy}.rs` | Buttons and labels, the ring for the keyboard, drawing only the visible part |
| `app/src/document.rs` | Markdown as formatted text, that can be selected |
| `app/src/theme.rs`, `glass.rs`, `wallpaper.rs` | Colours and fonts, and the blurred wallpaper |
| `app/src/ai_apps.rs` | Finds AI apps, adds and removes our entry in their settings |
| `app/src/helper.rs` | Runs `batch`, restarts after a crash, cancels |
| `app/src/results.rs` | Saves converted text without overwriting |
| `app/src/main.rs` | Start of the app, and the steps that the installer asks for |
| `app/src/files.rs` | Writing a file in one step, and reading JSON |
| `app/src/private.rs` | `hide_user`: never show the name of the user folder |
| `app/src/dirs.rs` | Every folder the app touches, and the `TWOMD_HOME` override |
| `app/src/preferences.rs` | Theme, and list or tiles. Kept in `~\.2md\window.json` |
| `app/src/driven.rs` | Only in test builds: drops files on the window |
| `app/src/system.rs` | Questions for Windows: size of text, and whether the app is open already |
| `app/assets/`, `app/src/assets.rs` | Fonts, icons and pictures. All of them end up inside the program |
| `installer/2md.nsi` | Installer: stop the helper, disconnect, reconnect |
| `installer/signpath/` | What SignPath may sign. Has to be pasted there after a change |
| `.github/workflows/installer.yml` | Tests, builds and checks the installer. A tag makes a draft of a release |
| `docs/` | Pictures for the README, and the code signing policy |
| `CHANGELOG.md`, `app/src/changelog.rs` | What is new, shown under Settings |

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
- Pictures, except TIFF, are not in `DOCUMENTS`, because a folder can have thousands of photos. They work when picked directly.

### Converting in the window

```
drop or choose -> Shell::add -> helper::convert, on a thread -> 2md-helper.exe batch
list changes  <- Shell::on_event (found, started, reading, done, failed) <- one JSON line per step
```

- One helper process converts the whole batch, one file at a time. Files added meanwhile wait in the queue
  of `Shell` and start as a new batch.
- The helper counts from 0 in each batch. `on_event` turns that into ids that stay unique while the app is open.
- The full text stays in memory. A tile shows the first 700 characters. Removing a file from the list frees its text.
  Closing the app loses all.
- If the helper crashes, or is silent for 10 minutes, that file fails and a new helper continues after it.
- Cancel stops the helper and empties the queue. Files that were already done stay.
- `save_all` never replaces a file: `report.md`, then `report (2).md`. `save_file` writes where the user said in the
  Windows dialog. That only asks about the name that was typed, so when we add `.md`, `save_as` replaces nothing either.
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
- Claude Code puts results over 50,000 characters in a file, where the AI only sees the beginning. `show_whole_parts`
  asks it not to.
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
| `~\.2md\window.json` | Theme, and list or tiles |
| `~\.2md\reconnect.json` | Apps to connect again after an update. Ignored when older than an hour |
| `<settings file>.bak-2md` | The settings of an AI app before our last change. Removed by the uninstaller |

### Installer

NSIS, for the current user only: `installer/2md.nsi`. It uses the folder and the registry keys of the versions made by
Tauri (up to 0.3.0), so it takes their place. It calls our own program, which then opens no window (`run_setup_step`):

- Before installing: ask people to close the app, then stop every `2md-helper.exe`, because Windows cannot replace a
  running program.
- After installing: `2md.exe --reconnect`.
- Before uninstalling: `--disconnect-all`, with `--forget` when the user also wants the settings deleted.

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
| Shown in the viewer | 60,000 characters formatted, 200,000 as Markdown | `shell.rs` |
| Waiting for the `claude` command | 30 s | `ai_apps.rs` |

## Commands

Run from the project folder, in PowerShell. Node only runs the scripts: there is nothing to `npm install`.

```powershell
npm run helper                                 # build helper/ into app/helper
npm start                                      # build the app and run it
npm run app                                    # only build it: app/target/quick/2md.exe
npm run installer                              # for sharing: app/target/release/2md_VERSION_x64-setup.exe

cargo test --profile quick --manifest-path helper\Cargo.toml
cargo test --profile quick --manifest-path app\Cargo.toml
python helper\tests\stress\files.py app\helper\2md-helper.exe FOLDER_WITH_DOCUMENTS 400
python helper\tests\stress\server.py app\helper\2md-helper.exe helper\tests\files

app\helper\2md-helper.exe convert FILE        # one file
npm run licenses                               # after changing a library
```

- `npm run installer` can sign with a certificate on this computer: `TWOMD_SIGN`, for example `/sha1 FINGERPRINT`. Set it in
  PowerShell, because Git Bash changes the `/`. Never put a certificate or its password in the project.
- `npm run helper` downloads the models, ONNX Runtime and PDFium once, and checks their fingerprints. Run it before the
  first build of the app, and **again after every change in `helper/`**.
- The first build of the app takes about 10 minutes, because of GPUI. After that it is half a minute.
- The tests use the libraries and models in `app/helper`. The profile `quick` links in half a minute, `release` in
  about three.
- `ort` must stay on the version that `oar-ocr` was written for, and `liteparse` is pinned: a new one can change what
  comes out. After updating one, compare the results of many real documents.
- The stress tests need Python, but nothing that is shipped does.

### GitHub, and signing

Signing is on hold: for now the user publishes versions that are not signed. It is ready, but not in use.

`.github/workflows/installer.yml` tests every pull request and builds the installer. For a tag it also makes a draft of a
release, which a person publishes. With the variable `SIGNPATH_ORGANIZATION_ID` and the secret `SIGNPATH_API_TOKEN`, SignPath
signs in two rounds: our programs and the uninstaller (`target/release/to-sign`), then the installer that is made again around
them (`TWOMD_SIGNED`). A person approves both in SignPath.

What [SignPath Foundation](https://signpath.org/terms) asks: only sign our own programs, never libraries of others; every
program has the product name `2md` and the version; the README and every release link to the "Code signing policy"; everything
in the app is open source; two-factor sign-in for everyone. The policy also has to say "Free code signing provided by
SignPath.io, certificate by SignPath Foundation". Put that back when applying.

## Rules that must not break

### Privacy and safety
- Files stay on the computer. Never add a converter that contacts the internet.
- The MCP server never reads private places (`is_private`), and answers the same whether a private file exists or not. Every
  path goes through `check_allowed`, which follows links first. Network paths are compared as text before
  anything touches them. Folder walks skip junctions. Any change here needs tests that try to get out.
- MCP tools only read. They never write files.
- Documents are untrusted: the viewer skips HTML, does not open links and does not load pictures.

- Never show the name of the user folder: people share pictures of their screen. Use `hide_user`. Copied text keeps it.
- Builds to share are made with `npm run installer`. It keeps the name of the user folder on this computer out of the
  program, and stops when it finds it. `cargo build` does not. It also refuses a build with the feature `driver`, which
  lets other programs control the window.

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
- Colours come from `Look` in `theme.rs`, which knows light and dark. Sizes are `r(pixels)`, so they grow with the size of
  text that people chose in Windows.
- The design is in FigCraft: `2md.figcraft`, with the pages "Foundations + Logo" and "Page". Change it there first.
- The glass is the wallpaper, blurred by us (`glass.rs`, `wallpaper.rs`). Do not use `acrylic` of Windows: it is plain grey
  on some computers and whenever the window is not in front. `even_out` gives any picture visible shapes, `tinted` adds
  the colour of the theme, and `haze` and the noise make it matte. Check text over a white and a black wallpaper after
  changing these.
- `card`, `muted` and `border` are see-through. Never put those three on something that must hide what is below it.
- Coral (`brand`) is a small accent, never an error. Errors are `bad`, which is redder on purpose.
- The title bar is ours. `window_control_area` tells Windows which part moves the window and which are its buttons.
- What people did on a page is in `Shell`, so nothing is lost when switching.
- Everything that can be pressed is `ringed`, has a `role` and an `aria_label`.
- Must work at 720x480, with 200% text size, and by keyboard only.

GPUI is not a browser. What we already found:
- Fonts: letters are not moved closer together unless `features()` says so. There is no space between letters, so
  headings use copies of Geist with other widths (`2md Tight`, `2md Tighter`, `2md Caps`, `2md Code`). DirectWrite reads words like "Wide" in the
  name of a font as a width, and then does not find it.
- Shadows are also drawn below the box, and show through the glass. That is why the ring is its own element.
- Pictures are smoothed together with what is next to them in memory. A stretched picture needs its edges outside of
  what is visible, and half see-through edges need the right colour below them. That is why the cards and their shadows
  are two pictures.
- The whole window is made again for each step of scrolling. Use `lazy.rs` for anything that can get long.
- `use gpui_kit::*` brings a `test` of its own. Tests need `use core::prelude::v1::test`.

## How to add things

**A file type**
1. Add it to `convert_bytes` in `convert.rs`.
2. Add it to `DOCUMENTS` in `search.rs`. Otherwise it only works when picked directly, and folders skip it.
   This is the case for `.log` today.
3. Name it in the README, in the description of `convert_to_markdown` and, if people would look for it, in `drop_screen`.
4. Add a test, then run `npm run helper`.

**An AI app:** add it to `find_others` in `ai_apps.rs`. `Found::json` is enough when the app has an `mcpServers`
list in a JSON file. Get every folder from `dirs.rs`, so `TWOMD_HOME` keeps working. Then add the name to
the README and to the "No AI apps were found" text in `apps_page.rs`.

**Something that takes time in the window:** do it in `cx.background_spawn`, then change `Shell` in `cx.spawn`. Errors are a
`String` that the user sees, through `tell`.

**An icon:** take the SVG of [Lucide](https://lucide.dev), put it in `app/assets/icons` and name it in `assets.rs`.

**A new logo:** change `app-icon.svg` and both `app/assets/logo*.svg`, which only have a size added. Then run
`npx @tauri-apps/cli icon app-icon.svg -o FOLDER` and copy `icon.ico` to `app/assets`. The thin light edge keeps the navy
tile visible on a dark taskbar.

**Pictures in the README** (`docs/images/`): take them again when the window changes, with made-up files only.

**A new version:** change the number in `package.json`, `app/Cargo.toml` and `helper/Cargo.toml`. Then add it at the top of `CHANGELOG.md`, which people read under Settings.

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
- Windows does not replace a program that runs, but it can be renamed. `npm run app` does that with the helper of a
  test build, which an AI app may be using.

## Testing the real window

**Always set `TWOMD_HOME` to an empty test folder.** Without it, Connect changes the real settings of the
AI apps on this computer.

Build with `cargo build --profile quick --features driver` in `app/`, and copy `app/helper` next to the program. Then the
window takes commands on stdin, one per line, and answers with JSON:

```
set GPUI_KIT_DRIVER=stdin, GPUI_KIT_DRIVER_SIZE=1000x680, TWOMD_HOME=an empty folder
set TWOMD_ADD=files or folders, with ; between them      (dropped on the window after a second)
set TWOMD_TEXT=2                                         (text at 200%)

wait 2000 | click 203 22 | key tab | scroll 500 400 0 -300 | screenshot C:/picture.png | quit
```

A driven window does not take the focus and leaves the clipboard alone. The windows to choose files and folders cannot be
driven. For those, use a normal build: UI Automation can press every button of ours by its `aria_label`, and
the dialogs of Windows take window messages (`EM_REPLACESEL` for the name, `WM_COMMAND` 1 or 2 for OK or Cancel). Put the
clipboard back afterwards. For the wallpaper, copy `TranscodedWallpaper` to the same place inside the test folder.

Every fixed bug gets a test. For larger changes, run QA with subagents that try to break the app, give them
marked screenshots as evidence to collect, fix what they find, and repeat.

## Git

Every version goes through the same steps, and then the next one starts:

1. Branch off `development`, for example `feat/pdf-liteparse`.
2. Pull request into `development`. Test it, merge it, delete the branch.
3. Pull request from `development` into `main`. The user lets Claude merge it alone, after the normal tests and a look at
   the real app.
4. Tag the merge on `main`, for example `v0.2.0`. The tag has a detailed description: what it is, what is new, what was
   tested, known limits, and the pull requests. Look at `git show v0.4.0`. No line may start with `#`.

- Assign the user (`Yosxxx`) to every pull request. End every commit, merges too, with the `Co-Authored-By` line of the
  Claude model that worked on it.
- Merge with a merge commit, never squash, so each feature keeps its own commit.
- `main` is for finished versions. Everything is public, so push only what builds and passes its tests.
- One commit per feature or fix, with a `feat:`, `fix:`, `docs:` or `chore:` prefix.
- Versions follow semantic versioning. Below 1.0.0, a new feature or a big change raises the middle number and a fix the
  last one. 1.0.0 is the first version that is finished, tested and signed.
- `v0.3.0` is the last version with Tauri, `v0.4.0` the first one that is fully on GPUI.
- Do not commit build output, `app/helper/` or `qa-report/`.

## Plan

1. 0.2.0, done: PDFs with liteparse, and nothing to set up before AI apps can read documents.
2. 0.3.0, done: the converter in Rust. Better Word, PowerPoint and Excel, and reading scans. The last version with Tauri.
3. 0.4.0, done: the window in GPUI, without Tauri. It looks the same as before.
4. 0.4.1, done: thorough tests, and what they found.
5. 0.4.2, done: open source, built on GitHub, and the first published release.

The user decided to stay on 0.4.2. Next are 0.4.3 for fixes, or 0.5.0 for new features. 1.0.0, with a signed installer, is on
hold until the user brings it up.

## Not done yet

- PDFs: about 1 in 20 tables comes out split or in the wrong place, and small headings can be missed (60 generated reports:
  81 of 85 tables, 153 of 179 headings).
- Audio and video. Handwriting, and scans in languages that PP-OCR does not know, such as Korean, Russian and Arabic.
- The installer is not signed, so Windows may show a warning. That is on hold, see the plan.
- The step that makes a draft of a release was repaired after 0.4.2 and has not run since. Look at it with the next tag.
- Real chats were only tried in Claude Code. Cursor's settings location is not confirmed by its own documentation.
- No real screen reader was tried. Plain texts and headings have no name in what Windows tells it.
- Settings shows the version and `CHANGELOG.md`, but cannot look for a newer version. They are published on
  [GitHub](https://github.com/Yosxxx/2md/releases).
- Windows only.
- PDF tools such as merge and split are an idea for later, after the main app is solid.

## Licences

`npm run licenses` gathers the texts of all libraries. Keep `LICENSES/` complete, and do not use the names or logos of Microsoft or Anthropic
as if this were their product.
