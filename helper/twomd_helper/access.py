"""Decides which files AI apps may read: documents on the drives of this computer.

Nothing has to be set up. Private places are refused: hidden folders, AppData, where browsers
keep passwords, and the folders of Windows and of programs.
"""

import ctypes
import os
from pathlib import Path
from urllib.parse import unquote, urlsplit
from urllib.request import url2pathname

from .errors import HelperError
from .paths import to_display, to_system

# Not documents of a person. They would also crowd out the real ones in a search.
PRIVATE = {
    "appdata", "node_modules", "__pycache__",
    "windows", "program files", "program files (x86)", "programdata", "system volume information", "recovery",
}  # fmt: skip

REMOVABLE, FIXED = 2, 3


def is_private(name: str) -> bool:
    """A file or folder that AI apps never see."""
    return name.startswith((".", "$")) or name.lower() in PRIVATE


def places() -> list[Path]:
    """Where to look for documents: the user folder first, then the other drives.

    TWOMD_HOME replaces all of them, so tests stay inside their own folder.
    """
    test_home = os.environ.get("TWOMD_HOME")
    if test_home:
        return [Path(test_home)]
    home = Path.home()
    # Asking for the type does not contact a network drive. Reading from it would.
    kind = ctypes.windll.kernel32.GetDriveTypeW
    drives = [Path(drive) for drive in os.listdrives() if kind(drive) in (REMOVABLE, FIXED)]
    return [home, *(drive for drive in drives if drive.drive.lower() != home.drive.lower())]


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


def _real(path: str | Path) -> Path:
    return Path(to_display(os.path.realpath(to_system(path))))


def _allowed(path: Path, folders: list[Path]) -> bool:
    for folder in folders:
        if path.is_relative_to(folder):
            names = path.relative_to(folder).parts
            # A colon opens a hidden part of a file or folder, and hides its real name.
            return not any(is_private(name) or ":" in name for name in names)
    return False


def check_allowed(path: Path, folders: list[Path]) -> Path:
    """Return the real path if AI apps may read it, or raise HelperError."""
    path = Path(to_display(os.path.abspath(path)))
    folders = [_real(folder) for folder in folders]
    # The same words for files that exist and files that do not.
    denied = HelperError(
        f"{path} cannot be read by AI apps. Only documents in the user folder and on other drives of this "
        "computer can. Hidden folders, AppData and network drives are private. The user can copy the file "
        "to Documents."
    )

    # Looking up a network path such as \\server\share already contacts that server,
    # so compare its text first.
    if not any(path.drive.lower() == folder.drive.lower() for folder in folders):
        raise denied
    # Follow links, so a shortcut cannot lead to a private place.
    real = _real(path)
    if not _allowed(real, folders):
        raise denied
    return real
