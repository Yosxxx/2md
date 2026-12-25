"""Turns one local file into Markdown."""

import codecs
import locale
import os
import queue
import re
import zipfile
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from pathlib import Path

from .errors import HelperError
from .paths import to_system

# MarkItDown accepts these but returns nothing without its online speech service.
AUDIO_AND_VIDEO = {".mp3", ".wav", ".m4a", ".mp4"}

# MarkItDown guesses the encoding from the start of a file, which goes wrong when the
# first special character comes late or the file is short.
TEXT = {".txt", ".md", ".csv", ".tsv", ".json", ".xml", ".html", ".htm", ".ipynb", ".log"}

MEGABYTE = 1024 * 1024
TOO_LARGE = "This file is too large to convert, or unpacks to something huge."

# Older formats that nothing here can read, with the program that can save a newer one.
OLD_FORMATS = {".doc": ("Word", ".docx"), ".rtf": ("Word", ".docx"), ".ppt": ("PowerPoint", ".pptx")}

# Each conversion borrows its own converter, so a slow file does not block the others.
_idle: queue.LifoQueue = queue.LifoQueue()


def _create():
    # Imported on first use because loading MarkItDown takes a while, and the
    # MCP server has to answer its first message quickly.
    from markitdown import ArchiveLimits, MarkItDown, PdfLimits

    from .fixes import EmailConverter, improve_tables
    from .progress import watch_pages
    from .sheets import CsvConverter, SheetConverter

    improve_tables()
    watch_pages()
    converter = MarkItDown(
        enable_plugins=False,
        # The defaults refuse a 300-page PDF and a Word file with a video in it. Tiny
        # files that unpack to something huge are still stopped by the compression ratio.
        archive_limits=ArchiveLimits(max_member_bytes=512 * MEGABYTE, max_total_bytes=1024 * MEGABYTE),
        pdf_limits=PdfLimits(
            max_input_bytes=512 * MEGABYTE, max_total_chars=50_000_000, max_output_chars=50_000_000
        ),
    )
    # Lower numbers are tried first. MarkItDown's own converters start at 0.
    for own in (SheetConverter(), CsvConverter(), EmailConverter()):
        converter.register_converter(own, priority=-1.0)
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


def _text_encoding(system_path: str) -> str:
    with open(system_path, "rb") as file:
        data = file.read()
    if data.startswith((codecs.BOM_UTF16_LE, codecs.BOM_UTF16_BE)):
        return "utf-16"
    # Plain letters in UTF-16 have a zero in every second byte.
    even, odd = data[:4000:2].count(0), data[1:4000:2].count(0)
    if max(even, odd) > len(data[:4000]) / 5 and min(even, odd) == 0:
        return "utf-16-le" if odd else "utf-16-be"
    try:
        data.decode("utf-8")
        return "utf-8-sig" if data.startswith(codecs.BOM_UTF8) else "utf-8"
    except UnicodeDecodeError:
        pass

    # Single special letters between plain ones, as in "Café", are a Western or Central
    # European encoding. These look alike, and the one of this computer fits best.
    special = re.findall(rb"[\x80-\xff]+", data)
    if sum(len(run) == 1 for run in special) >= len(special) / 2:
        own = locale.getencoding()
        for encoding in (own if own.startswith("cp") else "cp1252", "cp1252"):
            try:
                data.decode(encoding)
                return encoding
            except UnicodeDecodeError:
                continue

    from charset_normalizer import from_bytes

    best = from_bytes(data).best()
    # Latin-1 can read anything, so the user at least sees most of the text.
    return best.encoding if best else "latin-1"


def _refuse_zip_bombs(system_path: str) -> None:
    """MarkItDown checks this for Word and zip files, but not for Excel and PowerPoint."""
    if not zipfile.is_zipfile(system_path):
        return
    with zipfile.ZipFile(system_path) as archive:
        for entry in archive.infolist():
            if entry.file_size > 10 * MEGABYTE and entry.file_size > 100 * max(1, entry.compress_size):
                raise HelperError(TOO_LARGE)


def clean(text: str) -> str:
    """Replace broken characters, such as half an emoji, that cannot be sent or saved."""
    return text.encode("utf-8", "replace").decode("utf-8")


def convert_file(path: Path, report: Callable[[int], None] | None = None) -> str:
    """Return the file's contents as Markdown, or raise HelperError.

    `report` is called with the percentage that is done. Only for PDFs: others are quick.
    """
    system_path = to_system(path)
    if os.path.isdir(system_path):
        raise HelperError("This is a folder. Choose a file inside it.")
    if not os.path.isfile(system_path):
        raise HelperError(f"File not found: {path}")
    if path.suffix.lower() in AUDIO_AND_VIDEO:
        raise HelperError("Audio and video files are not supported.")
    if path.suffix.lower() in OLD_FORMATS:
        program, newer = OLD_FORMATS[path.suffix.lower()]
        raise HelperError(f"Open this file in {program} and save it as {newer} first.")
    if os.path.getsize(system_path) == 0:
        raise HelperError("This file is empty.")

    with _borrow() as converter:
        from .fixes import tidy_zip
        from .progress import report_pages
        from markitdown import ResourceLimitExceeded, StreamInfo, UnsupportedFormatException

        try:
            _refuse_zip_bombs(system_path)
            is_text = path.suffix.lower() in TEXT
            info = StreamInfo(charset=_text_encoding(system_path)) if is_text else None
            # Not for PDFs inside a zip file, where each one would start at zero again.
            with report_pages(report if path.suffix.lower() == ".pdf" else None):
                text = converter.convert_local(system_path, stream_info=info).markdown
            if path.suffix.lower() == ".zip":
                text = tidy_zip(path, system_path, text)
        except HelperError:
            raise
        except UnsupportedFormatException as exc:
            kind = path.suffix or "this kind of"
            raise HelperError(f"{kind} files are not supported.") from exc
        except PermissionError as exc:
            raise HelperError(
                "This file is in use or private. Close it in other programs and try again."
            ) from exc
        except OSError as exc:
            reason = os.strerror(exc.errno) if exc.errno else "it could not be opened"
            raise HelperError(f"This file could not be read: {reason}.") from exc
        except ResourceLimitExceeded as exc:
            raise HelperError(TOO_LARGE) from exc
        except MemoryError as exc:
            raise HelperError("This file is too large to convert.") from exc
        except Exception as exc:
            # Damaged files make the many format libraries fail in many ways.
            raise HelperError(
                "This file could not be read. It may be damaged or have a password."
            ) from exc

    if text is None:
        raise HelperError("Nothing in this zip file could be converted.")
    if "\0" in text:
        raise HelperError("This does not look like a document.")
    if not text.strip():
        raise HelperError("No text found. Scans and pictures cannot be read yet.")
    return clean(text)
