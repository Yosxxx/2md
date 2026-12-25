"""Finds documents in the allowed folders, so people can say "my latest invoice"."""

import heapq
import os
import time
from collections.abc import Callable, Iterator
from datetime import datetime, timedelta
from fnmatch import fnmatchcase
from pathlib import Path

from .convert import clean
from .paths import to_display, to_system

DOCUMENTS = {
    ".pdf", ".docx", ".xlsx", ".xls", ".pptx", ".msg", ".epub", ".html", ".htm",
    ".csv", ".tsv", ".json", ".xml", ".txt", ".md", ".ipynb", ".zip",
}  # fmt: skip
# Files that programs keep for themselves. They would crowd out real documents.
SKIPPED = {"appdata", "node_modules", "__pycache__"}
MAX_RESULTS = 50
MAX_SECONDS = 10


def _skip(root: str, folder: str) -> bool:
    if folder.startswith((".", "$")) or folder.lower() in SKIPPED:
        return True
    # os.walk does not follow symbolic links, but it does follow Windows junctions,
    # which could lead out of the allowed folders.
    return os.path.isjunction(os.path.join(root, folder))


def walk_documents(
    top: str | Path, deadline: float, unreadable: Callable[[OSError], None] | None = None
) -> Iterator[str]:
    """Yield every document in a folder and its subfolders. Raises TimeoutError."""
    # Always the prefixed form, because a short folder can contain long paths.
    text = os.path.abspath(top)
    start = "\\\\?\\" + text if text[1:3] == ":\\" else text
    for root, subfolders, files in os.walk(start, onerror=unreadable):
        if time.monotonic() > deadline:
            raise TimeoutError
        subfolders[:] = [folder for folder in subfolders if not _skip(root, folder)]
        for file in files:
            # Office keeps "~$" lock files next to documents that are open.
            if os.path.splitext(file)[1].lower() in DOCUMENTS and not file.startswith("~$"):
                yield to_display(os.path.join(root, file))


def _matches(file: str, words: list[str]) -> bool:
    file = file.lower()
    return all(fnmatchcase(file, word) if "*" in word or "?" in word else word in file for word in words)


def _line(changed: float, size: int, path: str) -> str:
    try:
        # Unlike fromtimestamp, this also works for dates before 1970.
        date = f"{datetime.fromtimestamp(0) + timedelta(seconds=changed):%Y-%m-%d %H:%M}"
    except (OverflowError, ValueError):
        date = "on an unknown date"
    return f"{path} (changed {date}, {max(1, size // 1024)} KB)"


def find_files(folders: list[Path], name: str = "") -> str:
    """List matching documents, newest first. Every word must be in the file name."""
    words = name.lower().split()
    deadline = time.monotonic() + MAX_SECONDS
    found: dict[str, tuple[float, int, str]] = {}
    closed: list[str] = []
    notes: list[str] = []

    try:
        for top in folders:
            errors = lambda exc: closed.append(to_display(exc.filename))  # noqa: E731
            for path in walk_documents(top, deadline, errors):
                if not _matches(os.path.basename(path), words):
                    continue
                try:
                    info = os.stat(to_system(path))
                except OSError:
                    continue
                # The key removes repeats when one allowed folder is inside another.
                found[os.path.normcase(path)] = (info.st_mtime, info.st_size, path)
    except TimeoutError:
        notes.append("[The search was stopped because it took too long, so some files may be missing.]")

    if closed:
        shown = "; ".join(closed[:5]) + (f" and {len(closed) - 5} more" if len(closed) > 5 else "")
        notes.append(f"[These folders could not be opened: {shown}. They may be moved, unplugged or private.]")

    if found:
        newest = heapq.nlargest(MAX_RESULTS, found.values())
        lines = [_line(*file) for file in newest]
        if len(found) > len(newest):
            notes.insert(0, f"[{len(found)} documents match. These are the newest {len(newest)}.]")
    else:
        what = f'No documents match "{name}".' if words else "No documents were found."
        lines = [f"{what} Allowed folders: " + "; ".join(str(folder) for folder in folders)]
    return clean("\n".join(lines + notes))
