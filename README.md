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

PDFs are read by [liteparse](https://github.com/run-llama/liteparse), Office files by
[anydoc](https://github.com/firecrawl/anydoc) and [calamine](https://github.com/tafia/calamine), and scans by
[PP-OCR](https://github.com/PaddlePaddle/PaddleOCR). This project is not made by or connected to
Microsoft or Anthropic.

## Install it

Download the installer from the [releases](https://github.com/Yosxxx/2md/releases) and open it. It is for Windows, 64-bit, and
needs no administrator. It is not signed yet, so Windows may show a warning: see the
[code signing policy](docs/code-signing-policy.md).

To remove 2md, use Installed apps in the settings of Windows. That also disconnects your AI apps.

## What it can turn into Markdown

| Kind | Files |
| --- | --- |
| PDF | `.pdf`, also scans |
| Text documents | Word (`.docx`, `.docm`, `.doc`), `.odt`, `.rtf`, `.epub` |
| Presentations | PowerPoint (`.pptx`, `.pptm`, `.ppsx`, `.ppt`), `.odp` |
| Tables | Excel (`.xlsx`, `.xlsm`, `.xlsb`, `.xls`), `.ods`, `.csv`, `.tsv` |
| Pictures with text | `.png`, `.jpg`, `.tif`, `.bmp`, `.gif`, `.webp` |
| Web pages and email | `.html`, and Outlook emails (`.msg`) |
| Others | Jupyter notebooks (`.ipynb`), `.zip` with any of these inside, and plain text such as `.txt`, `.json` and `.xml` |

Scans and pictures are read on this computer too, in Latin letters, Chinese and Japanese. Audio, video and handwriting are
not supported.

## How it fits together

| Folder | What it does |
| --- | --- |
| `app/` | The window (Rust, [GPUI](https://gpui.rs)): files, settings, connecting AI apps |
| `helper/` | The converter and the MCP server (Rust) |
| `installer/` | The installer (NSIS), and what may be signed |

AI apps start the helper by themselves, so the window does not have to be open.

## What AI apps get

Two tools, on the MCP server `2md-desktop`:

- `find_files` lists documents in your user folder and on other drives, newest first.
- `convert_to_markdown` returns one document as Markdown. Long documents come in parts.

## What AI apps can read

- All documents in your user folder and on other drives, so only connect AI apps you trust.
- Not hidden folders, AppData (where browsers keep passwords), Windows and program folders, or network drives.
- Only files on this computer. Web links are refused.
- The text an AI app reads is sent to that app. Files you convert in the window are not sent anywhere.

## Build it

You need Windows, Node, Rust and the Visual Studio C++ build tools. Node only runs the scripts, so there is nothing to
install for it.

```powershell
npm run helper       # builds the converter, run again after changing helper/
npm start            # builds the app and runs it, the first time takes about 10 minutes
npm run installer    # makes the installer
```

The installer ends up in `app/target/release/`.

## Test it

```powershell
cargo test --profile quick --manifest-path helper\Cargo.toml
cargo test --profile quick --manifest-path app\Cargo.toml
```

Set the environment variable `TWOMD_HOME` to an empty folder to run the app without touching your
real settings of any AI app.

## Files it keeps

- `%USERPROFILE%\.2md\window.json`: light or dark, and list or tiles.
- `%USERPROFILE%\.2md\reconnect.json`: only during an update, the apps to connect again afterwards.
- `*.bak-2md` next to the settings of each connected app: a copy from just before the last change.
  Uninstalling removes these.

## Code signing policy

The installers are not signed. Every one since 0.4.2 is made by [GitHub](.github/workflows/installer.yml) from the public code.
The [whole policy](docs/code-signing-policy.md) says who approves a version, what would be signed, and what 2md does with
your data.

## Licence

[MIT](LICENSE). The licences of the libraries inside 2md are in [LICENSES](LICENSES).
