"""Small corrections to MarkItDown's own converters."""

import zipfile
from pathlib import Path
from typing import Any, BinaryIO

from bs4 import UnicodeDammit
from markitdown import DocumentConverterResult, StreamInfo
from markitdown.converters import HtmlConverter, OutlookMsgConverter
from markitdown.converters._markdownify import _CustomMarkdownify


def escape_bars_in_tables() -> None:
    """A "|" inside a cell of a Word, PowerPoint or web table would start a new column."""

    def fixed(original):
        def convert(self, el, text, *args, **kwargs):
            return original(self, el, text.replace("|", "\\|"), *args, **kwargs)

        return convert

    for name in ("convert_td", "convert_th"):
        original = getattr(_CustomMarkdownify, name)
        if original.__qualname__.startswith("escape_bars"):
            return
        setattr(_CustomMarkdownify, name, fixed(original))


class EmailConverter(OutlookMsgConverter):
    """MarkItDown reads only the plain text of an email, but many have only a formatted one."""

    def convert(self, file_stream: BinaryIO, stream_info: StreamInfo, **kwargs: Any) -> DocumentConverterResult:
        import olefile

        start = file_stream.tell()
        result = super().convert(file_stream, stream_info, **kwargs)
        head, heading, body = result.markdown.partition("## Content")
        if body.strip():
            return result

        file_stream.seek(start)
        with olefile.OleFileIO(file_stream) as message:
            for name in ("__substg1.0_10130102", "__substg1.0_1013001F"):
                if message.exists(name):
                    data = message.openstream(name).read()
                    html = data.decode("utf-16-le") if name.endswith("F") else UnicodeDammit(data).unicode_markup
                    body = HtmlConverter().convert_string(html or "").markdown.strip()
        body = body.strip() or "[The text of this email is saved in a format that cannot be read yet.]"
        return DocumentConverterResult(markdown=f"{head}{heading or '## Content'}\n\n{body}", title=result.title)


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
