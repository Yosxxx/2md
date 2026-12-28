# Code signing policy

> The installers are not signed yet, so Windows may show a warning. 2md has not applied for a certificate. This page says how
> signing works once it has one, from [SignPath Foundation](https://signpath.org) through
> [SignPath.io](https://about.signpath.io).

## What is signed

The installer, and the three programs that are made from the code in this repository: `2md.exe`, `2md-helper.exe` and the
uninstaller. The libraries next to them belong to others, and keep the signature that they have.

Every signed version is built by [GitHub Actions](../.github/workflows/installer.yml) from a tag of this repository, and is
approved by hand.

## Roles

| Role | Who |
| --- | --- |
| Committers and reviewers | [Yosxxx](https://github.com/Yosxxx) |
| Approvers | [Yosxxx](https://github.com/Yosxxx) |

Changes by anyone else are reviewed before they are merged.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the
person installing or operating it.

- Files that you convert in the window stay on your computer.
- An AI app that you connect starts 2md by itself, and gets the names and the text of the documents it asks for. What
  happens with that text is up to that app. No app is connected until you click Connect, and you can disconnect it at any
  time.
- The library that reads scans, ONNX Runtime by Microsoft, can report how it is used. 2md switches that off.

## What the installer changes

- It installs 2md for your user account only, with a shortcut in the Start menu, and one on the desktop if you want.
- It stops the converter of an older version while it is replaced.
- Settings of AI apps only change when you click Connect. To remove 2md, use Installed apps in the settings of Windows. That
  also disconnects every AI app.
