"""Turns one local file into Markdown."""

import os
import queue
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path

from .errors import HelperError
from .paths import to_system

# MarkItDown accepts these but returns nothing without its online speech service.
AUDIO_AND_VIDEO = {".mp3", ".wav", ".m4a", ".mp4"}

# Each conversion borrows its own converter, so a slow file does not block the others.
_idle: queue.LifoQueue = queue.LifoQueue()


def _create():
    # Imported on first use because loading MarkItDown takes a while, and the
    # MCP server has to answer its first message quickly.
    from markitdown import MarkItDown

    from .sheets import SheetConverter

    converter = MarkItDown(enable_plugins=False)
    # Lower numbers are tried first. MarkItDown's own converters start at 0.
    converter.register_converter(SheetConverter(), priority=-1.0)
    return converter


@contextmanager
def _borrow() -> Iterator:
    try:
        converter = _idle.get_nowait()
    except queue.Empty:
        converter = _create()
    try:
        yield converter
    finally:
        _idle.put(converter)


def clean(text: str) -> str:
    """Replace broken characters, such as half an emoji, that cannot be sent or saved."""
    return text.encode("utf-8", "replace").decode("utf-8")


def convert_file(path: Path) -> str:
    """Return the file's contents as Markdown, or raise HelperError."""
    system_path = to_system(path)
    if os.path.isdir(system_path):
        raise HelperError(f"{path.name} is a folder. Choose a file inside it.")
    if not os.path.isfile(system_path):
        raise HelperError(f"File not found: {path}")
    if path.suffix.lower() in AUDIO_AND_VIDEO:
        raise HelperError("Audio and video files are not supported.")
    if os.path.getsize(system_path) == 0:
        raise HelperError(f"{path.name} is empty.")

    with _borrow() as converter:
        from markitdown import UnsupportedFormatException

        try:
            text = converter.convert_local(system_path).markdown
        except UnsupportedFormatException as exc:
            kind = path.suffix or "this kind of"
            raise HelperError(f"{kind} files are not supported.") from exc
        except PermissionError as exc:
            raise HelperError(
                f"Could not open {path.name}. Close it in other programs, "
                "check that you may read it, then try again."
            ) from exc
        except OSError as exc:
            reason = os.strerror(exc.errno) if exc.errno else "it could not be opened"
            raise HelperError(f"Could not read {path.name}: {reason}.") from exc
        except MemoryError as exc:
            raise HelperError(f"{path.name} is too large to convert.") from exc
        except Exception as exc:
            # Damaged files make the many format libraries fail in many ways.
            raise HelperError(
                f"Could not convert {path.name}. "
                "It may be damaged or protected with a password."
            ) from exc

    if "\0" in text:
        raise HelperError(f"{path.name} does not look like a document.")
    if not text.strip():
        raise HelperError(
            f"No text found in {path.name}. "
            "It may be a scan or an image, which this version cannot read."
        )
    return clean(text)
