# Doc2MD

Turn documents into Markdown, for you and for Claude.

- **In the window:** drop in a PDF, Word, Excel or PowerPoint file, then copy or save the Markdown.
- **In Claude:** choose which folders Claude may read, click Connect, and ask Claude to find or read a file.

Doc2MD is a working name. The converting is done by Microsoft's
[MarkItDown](https://github.com/microsoft/markitdown). This project is not made by or connected to
Microsoft or Anthropic.

## How it fits together

| Folder | What it does |
| --- | --- |
| `src/` | The window (React, Tailwind, shadcn/ui) |
| `src-tauri/` | The app around it (Rust): files, settings, connecting to Claude, installer |
| `helper/` | A small Python program with MarkItDown and the MCP server |

The installer contains the helper as a ready-made program, so people do not need Python. Claude
starts it by itself, so the window does not have to be open.

## What Claude gets

Two tools, on the MCP server `doc2md-desktop`:

- `find_files` lists documents in the allowed folders, newest first.
- `convert_to_markdown` returns one document as Markdown. Long documents come in parts.

## What Claude can read

- Only files in the folders you add in the app, and the folders inside them. None by default.
- Only files on this computer. Web links are refused.
- The text of a file Claude reads is sent to Claude. Files you convert in the window are not sent anywhere.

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

Set the environment variable `DOC2MD_HOME` to an empty folder to run the app without touching your
real Claude settings.

## Files it keeps

- `%USERPROFILE%\.doc2md\settings.json`: the folders Claude may read.
- `claude_desktop_config.json.bak-doc2md`: a copy of Claude's settings from just before the last change,
  next to the original.
