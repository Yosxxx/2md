"""Decides which files AI apps may read.

The app writes the allowed folders to a settings file. It is read again on every
request, so a change in the app takes effect without restarting anything.
"""

import json
import os
from pathlib import Path
from urllib.parse import unquote, urlsplit
from urllib.request import url2pathname

from . import APP_NAME
from .errors import HelperError
from .paths import to_display, to_system

NO_FOLDERS = (
    f"No folders are allowed yet. Ask the user to open {APP_NAME} and add a folder "
    "that AI apps may read."
)


def load_allowed_folders(settings_path: Path) -> list[Path]:
    try:
        # utf-8-sig also accepts the BOM that Notepad and PowerShell can add.
        data = json.loads(settings_path.read_text(encoding="utf-8-sig"))
    except FileNotFoundError:
        return []
    except (OSError, ValueError) as exc:
        raise HelperError(
            f"The {APP_NAME} settings could not be read. Open {APP_NAME} to fix them."
        ) from exc

    folders = data.get("allowedFolders", []) if isinstance(data, dict) else []
    if not isinstance(folders, list):
        return []
    # An entry without a drive would depend on where this program was started.
    return [Path(f) for f in folders if isinstance(f, str) and Path(f).is_absolute()]


def parse_location(location: str) -> Path:
    """Accept a normal path or a file: URI. Nothing else, so no web requests."""
    location = location.strip().strip('"')
    if not location:
        raise HelperError("No file path was given.")
    if "\0" in location or len(location) > 32_000:
        raise HelperError("That is not a valid file path.")

    if location.lower().startswith("file:"):
        parts = urlsplit(location)
        if parts.netloc.lower() not in ("", "localhost"):
            raise HelperError("Files on other computers cannot be opened by link.")
        path = Path(url2pathname(parts.path) if os.name == "nt" else unquote(parts.path))
    elif "://" in location or location.lower().startswith("data:"):
        raise HelperError("Only files on this computer can be opened, not web links.")
    else:
        path = Path(location)

    if not path.is_absolute():
        raise HelperError("Give the full path, for example C:\\Users\\me\\report.pdf")
    return path


def _inside(path: Path, folders: list[Path]) -> bool:
    return any(path.is_relative_to(folder) for folder in folders)


def _real(path: str | Path) -> Path:
    return Path(to_display(os.path.realpath(to_system(path))))


def check_allowed(path: Path, folders: list[Path]) -> Path:
    """Return the real path if it is inside an allowed folder, or raise HelperError."""
    path = Path(to_display(os.path.abspath(path)))
    allowed = [_real(folder) for folder in folders]
    denied = HelperError(
        f"{path} is outside the folders AI apps may read. Allowed folders: "
        + "; ".join(str(folder) for folder in folders)
        + f". The user can add more in {APP_NAME}."
    )

    # Looking up a network path such as \\server\share already contacts that server,
    # so compare its text first.
    if path.drive.startswith("\\\\") and not _inside(path, folders + allowed):
        raise denied
    # Follow links, so a shortcut inside an allowed folder cannot lead out.
    real = _real(path)
    if not _inside(real, allowed):
        raise denied
    return real
