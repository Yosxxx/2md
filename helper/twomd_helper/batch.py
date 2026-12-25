"""Converts many files in one go, for the app window.

The app sends one line with a JSON list of files and folders, then keeps stdin open.
Every reply is one line of JSON:

    {"files": [...]}               all files found, in order; "index" below points into it
    {"index": 0}                   started
    {"index": 0, "percent": 40}    how far it is, for PDFs only
    {"index": 0, "text": "..."}    done
    {"index": 0, "error": "..."}   failed, with the reason
    {"problem": "..."}             nothing could be converted at all
"""

import ctypes
import json
import msvcrt
import os
import sys
import threading
import time
from pathlib import Path
from typing import BinaryIO

from .convert import convert_file
from .errors import HelperError
from .search import walk_documents

MAX_FILES = 1000
MAX_SECONDS = 20


def _stop_when_the_app_is_gone() -> None:
    # Looks at the pipe once a second. Waiting in a read would be simpler, but on
    # Windows a waiting read blocks other threads from loading libraries.
    pipe = msvcrt.get_osfhandle(sys.stdin.fileno())
    peek = ctypes.WinDLL("kernel32").PeekNamedPipe
    peek.argtypes = [ctypes.c_void_p] * 6
    while peek(pipe, None, None, None, None, None):
        time.sleep(1)
    os._exit(1)


def expand(paths: list[str]) -> list[str]:
    """Replace each folder with the documents inside it, and drop repeats."""
    files: dict[str, str] = {}
    deadline = time.monotonic() + MAX_SECONDS
    try:
        for path in paths:
            for file in sorted(walk_documents(path, deadline)) if os.path.isdir(path) else [path]:
                files.setdefault(os.path.normcase(file), file)
    except TimeoutError as exc:
        raise HelperError("That folder is too large to search. Choose a smaller one.") from exc
    if not files:
        raise HelperError("There are no documents in that folder.")
    if len(files) > MAX_FILES:
        raise HelperError(
            f"That is {len(files):,} files. Convert up to {MAX_FILES:,} at a time."
        )
    return list(files.values())


def run(output: BinaryIO) -> int:
    def send(message: dict) -> None:
        # ASCII only, so no line separator inside a document can split the line.
        output.write(json.dumps(message).encode("ascii") + b"\n")
        output.flush()

    paths = json.loads(sys.stdin.buffer.readline())
    threading.Thread(target=_stop_when_the_app_is_gone, daemon=True).start()

    try:
        files = expand(paths)
    except HelperError as exc:
        send({"problem": str(exc)})
        return 2

    send({"files": files})
    for index, file in enumerate(files):
        send({"index": index})
        try:
            text = convert_file(Path(file), lambda percent: send({"index": index, "percent": percent}))
            send({"index": index, "text": text})
        except HelperError as exc:
            send({"index": index, "error": str(exc)})
    return 0
