"""Finds documents in the allowed folders, so people can say "my latest invoice"."""

import heapq
import os
import time
from datetime import datetime
from pathlib import Path

DOCUMENTS = {
    ".pdf", ".docx", ".xlsx", ".xls", ".pptx", ".msg", ".epub", ".html", ".htm",
    ".csv", ".json", ".xml", ".txt", ".md", ".ipynb", ".zip",
}  # fmt: skip
MAX_RESULTS = 50
MAX_SECONDS = 10


def _skip(root: str, folder: str) -> bool:
    if folder.startswith((".", "$")) or folder.lower() == "node_modules":
        return True
    # os.walk does not follow symbolic links, but it does follow Windows junctions,
    # which could lead out of the allowed folders.
    return os.path.isjunction(os.path.join(root, folder))


def find_files(folders: list[Path], name: str = "") -> str:
    """List matching documents, newest first. Every word must be in the file name."""
    words = name.lower().split()
    deadline = time.monotonic() + MAX_SECONDS
    found: dict[str, tuple[float, int, str]] = {}
    complete = True

    for top in folders:
        for root, subfolders, files in os.walk(top):
            if time.monotonic() > deadline:
                complete = False
                break
            subfolders[:] = [folder for folder in subfolders if not _skip(root, folder)]
            for file in files:
                lower = file.lower()
                # Office keeps "~$" lock files next to documents that are open.
                if os.path.splitext(lower)[1] not in DOCUMENTS or lower.startswith("~$"):
                    continue
                if not all(word in lower for word in words):
                    continue
                path = os.path.join(root, file)
                try:
                    info = os.stat(path)
                except OSError:
                    continue
                # The key removes repeats when one allowed folder is inside another.
                found[os.path.normcase(path)] = (info.st_mtime, info.st_size, path)

    if not found:
        text = f'No documents match "{name}".' if words else "There are no documents in the allowed folders."
        text += " Allowed folders: " + "; ".join(str(folder) for folder in folders)
    else:
        newest = heapq.nlargest(MAX_RESULTS, found.values())
        lines = [
            f"{path} (changed {datetime.fromtimestamp(changed):%Y-%m-%d %H:%M}, {max(1, size // 1024)} KB)"
            for changed, size, path in newest
        ]
        if len(found) > len(newest):
            lines.append(f"[{len(found)} documents match. These are the newest {len(newest)}.]")
        text = "\n".join(lines)
    if not complete:
        text += "\n[The search was stopped because it took too long, so some files may be missing.]"
    return text
