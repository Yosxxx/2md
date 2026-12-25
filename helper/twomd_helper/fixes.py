"""Small corrections to MarkItDown's own converters."""

import struct
import zipfile
from datetime import datetime, timedelta
from pathlib import Path
from typing import Any, BinaryIO

from bs4 import UnicodeDammit
from markitdown import DocumentConverterResult, StreamInfo
from markitdown.converters import HtmlConverter, OutlookMsgConverter
from markitdown.converters._markdownify import _CustomMarkdownify


def improve_tables() -> None:
    """Fix tables from Word, PowerPoint and web pages.

    A "|" inside a cell would start a new column, and a table without a heading row
    would get an empty one.
    """
    if getattr(_CustomMarkdownify, "improved", False):
        return

    def escape_bars(original):
        return lambda self, el, text, *args, **kwargs: original(self, el, text.replace("|", "\\|"), *args, **kwargs)

    create = _CustomMarkdownify.__init__

    def create_with_heading(self, **options):
        create(self, **{"table_infer_header": True, **options})

    _CustomMarkdownify.convert_td = escape_bars(_CustomMarkdownify.convert_td)
    _CustomMarkdownify.convert_th = escape_bars(_CustomMarkdownify.convert_th)
    _CustomMarkdownify.__init__ = create_with_heading
    _CustomMarkdownify.improved = True


class EmailConverter(OutlookMsgConverter):
    """Adds what MarkItDown leaves out: CC, date, attachments and formatted text."""

    def convert(self, file_stream: BinaryIO, stream_info: StreamInfo, **kwargs: Any) -> DocumentConverterResult:
        import olefile

        start = file_stream.tell()
        result = super().convert(file_stream, stream_info, **kwargs)
        head, _, body = result.markdown.partition("## Content")
        file_stream.seek(start)
        with olefile.OleFileIO(file_stream) as message:
            details = [
                f"**{name}:** {value}"
                for name, value in [
                    ("CC", _text(message, "0E02")),
                    ("Date", _date(message)),
                    ("Attachments", ", ".join(_attachments(message))),
                ]
                if value
            ]
            body = body.strip() or _formatted_text(message)
        body = body or "[The text of this email is saved in a format that cannot be read yet.]"
        markdown = "\n".join([head.rstrip(), *details]) + f"\n\n## Content\n\n{body}"
        return DocumentConverterResult(markdown=markdown, title=result.title)


def _text(message: Any, tag: str, folder: str = "") -> str:
    """One text property of an email. 001F is Unicode, 001E is the older kind."""
    for kind, encoding in (("001F", "utf-16-le"), ("001E", "cp1252")):
        name = f"{folder}__substg1.0_{tag}{kind}"
        if message.exists(name):
            return message.openstream(name).read().decode(encoding, "replace").strip("\0 ")
    return ""


def _date(message: Any) -> str:
    if not message.exists("__properties_version1.0"):
        return ""
    data = message.openstream("__properties_version1.0").read()[32:]
    for position in range(0, len(data) - 15, 16):
        tag, _, value = struct.unpack_from("<IIQ", data, position)
        # When it was sent, or else when it arrived.
        if tag in (0x00390040, 0x0E060040) and value:
            try:
                sent = datetime(1601, 1, 1) + timedelta(microseconds=value // 10)
            except OverflowError:
                return ""
            return f"{sent:%Y-%m-%d %H:%M} UTC"
    return ""


def _attachments(message: Any) -> list[str]:
    folders = sorted({parts[0] for parts in message.listdir() if parts[0].startswith("__attach_version1.0_")})
    names = [_text(message, "3707", f"{folder}/") or _text(message, "3704", f"{folder}/") for folder in folders]
    return [name for name in names if name]


def _formatted_text(message: Any) -> str:
    html = _text(message, "1013")
    if not html and message.exists("__substg1.0_10130102"):
        html = UnicodeDammit(message.openstream("__substg1.0_10130102").read()).unicode_markup or ""
    return HtmlConverter().convert_string(html).markdown.strip() if html else ""


def tidy_zip(path: Path, system_path: str, text: str) -> str | None:
    """Drop the private folder path and name the files that were skipped.

    Returns None when nothing in the zip file could be converted.
    """
    if "\n## File: " not in text:
        return None
    text = text.replace(f"`{system_path}`", f"`{path.name}`", 1)
    with zipfile.ZipFile(system_path) as archive:
        names = [entry.filename for entry in archive.infolist() if not entry.is_dir()]
    skipped = [name for name in names if f"\n## File: {name}\n" not in text]
    if skipped:
        shown = ", ".join(skipped[:20]) + (f" and {len(skipped) - 20} more" if len(skipped) > 20 else "")
        text += f"\n\n[Not converted: {shown}]"
    return text
