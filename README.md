# 2md

Turn documents into Markdown, for you and for your AI apps.

![A PDF report in 2md, turned into headings, text and a table](docs/images/document.webp)

| Convert many files at once | Light or dark | Connect your AI apps |
| --- | --- | --- |
| ![The list of converted files](docs/images/files.webp) | ![The same list in the dark look](docs/images/dark.webp) | ![The page to connect AI apps](docs/images/connect.webp) |

- **In the window:** drop in files or a whole folder, look at the result, then copy or save the Markdown.
- **In AI apps:** click Connect, and ask your AI to find or read a file.
  Works with Claude Desktop, Claude Code, Codex, Antigravity, VS Code (GitHub Copilot) and Cursor. Other
  apps that support MCP can use the manual setup shown in the window.

PDFs are read by [liteparse](https://github.com/run-llama/liteparse), and most other files by Microsoft's
[MarkItDown](https://github.com/microsoft/markitdown). This project is not made by or connected to
Microsoft or Anthropic.

## How it fits together

| Folder | What it does |
| --- | --- |
| `src/` | The window (React, Tailwind, shadcn/ui) |
| `src-tauri/` | The app around it (Rust): files, settings, connecting AI apps, installer |
| `helper/` | A small Python program with MarkItDown and the MCP server |

The installer contains the helper as a ready-made program, so people do not need Python. AI apps
start it by themselves, so the window does not have to be open.

## What AI apps get

Two tools, on the MCP server `2md-desktop`:

- `find_files` lists documents in your user folder and on other drives, newest first.
- `convert_to_markdown` returns one document as Markdown. Long documents come in parts.

## What they can read

- All documents in your user folder and on other drives, so only connect AI apps you trust.
- Not hidden folders, AppData (where browsers keep passwords), Windows and program folders, or network drives.
- Only files on this computer. Web links are refused.
- The text an AI app reads is sent to that app. Files you convert in the window are not sent anywhere.

Scans, images, audio and video are not supported yet.

## Build it

You need Windows, Python 3.12, Node, Rust and the Visual Studio C++ build tools.

```powershell
npm install
npm run helper        # packs the Python helper, run again after changing helper/
npm run tauri dev     # run the app
npm run tauri build   # make the installer
```

The installer ends up in `src-tauri/target/release/bundle/nsis/`.

## Test it

```powershell
helper\.venv\Scripts\python -m pytest helper\tests
cargo test --manifest-path src-tauri\Cargo.toml
```

Set the environment variable `TWOMD_HOME` to an empty folder to run the app without touching your
real settings of any AI app.

## Files it keeps

- `%USERPROFILE%\.2md\reconnect.json`: only during an update, the apps to connect again afterwards.
- `*.bak-2md` next to the settings of each connected app: a copy from just before the last change.
  Uninstalling removes these.
