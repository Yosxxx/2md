"""Turns one local file into Markdown."""

import os
import threading
from pathlib import Path

from .errors import HelperError

# MarkItDown accepts these but returns nothing without its online speech service.
AUDIO_AND_VIDEO = {".mp3", ".wav", ".m4a", ".mp4"}

_lock = threading.Lock()
_converter = None


def _get_converter():
    # Imported on first use because loading MarkItDown takes a while, and the
    # MCP server has to answer Claude's first message quickly.
    global _converter
    if _converter is None:
        from markitdown import MarkItDown

        _converter = MarkItDown(enable_plugins=False)
    return _converter


def convert_file(path: Path) -> str:
    """Return the file's contents as Markdown, or raise HelperError."""
    if path.is_dir():
        raise HelperError(f"{path.name} is a folder. Choose a file inside it.")
    if not path.is_file():
        raise HelperError(f"File not found: {path}")
    if path.suffix.lower() in AUDIO_AND_VIDEO:
        raise HelperError("Audio and video files are not supported.")

    with _lock:
        converter = _get_converter()
        from markitdown import FileConversionException, UnsupportedFormatException

        try:
            text = converter.convert_local(str(path)).markdown
        except UnsupportedFormatException as exc:
            kind = path.suffix or "this kind of"
            raise HelperError(f"{kind} files are not supported.") from exc
        except FileConversionException as exc:
            raise HelperError(
                f"Could not convert {path.name}. "
                "It may be damaged or protected with a password."
            ) from exc
        except OSError as exc:
            reason = os.strerror(exc.errno) if exc.errno else "it could not be opened"
            raise HelperError(f"Could not read {path.name}: {reason}.") from exc

    if not text.strip():
        raise HelperError(
            f"No text found in {path.name}. "
            "It may be a scan or an image, which this version cannot read."
        )
    return text
