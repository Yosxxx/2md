"""PDFs, read with liteparse.

MarkItDown loses the spaces between words as soon as one page has a table, and knows no
headings. liteparse judges each gap by the font, and finds headings, lists and tables.
If it cannot read a file, MarkItDown's own converter gets a try.
"""

import re
from typing import Any, BinaryIO

# Here and not in `convert`, where a missing file would go unnoticed and MarkItDown would take over.
from liteparse import LiteParse
from markitdown import DocumentConverterResult, StreamInfo
from markitdown.converters import PdfConverter

# How liteparse starts and ends its own tables. HTML that is part of the text looks different.
HTML_TABLE = re.compile(r"^<table>\n<tr>\n.*?\n</table>$", re.DOTALL | re.MULTILINE)


class PdfReader(PdfConverter):
    def convert(self, file_stream: BinaryIO, stream_info: StreamInfo, **kwargs: Any) -> DocumentConverterResult:
        parser = LiteParse(
            output_format="markdown",
            quiet=True,
            # Never on: it can use models from the internet.
            ocr_enabled=False,
            image_mode="off",
            max_pages=1_000_000,
            # Keep the text exact: lines that repeat on each page, and the quotes as they are.
            keep_headers_footers=True,
            normalize_punctuation=False,
        )
        return DocumentConverterResult(markdown=plain_tables(parser.parse(file_stream.read()).text))


def plain_tables(text: str) -> str:
    """Turn tables with merged cells from HTML, which the viewer hides, into Markdown."""
    return HTML_TABLE.sub(lambda match: _table(match[0]), text)


def _table(html: str) -> str:
    from bs4 import BeautifulSoup

    cells: dict[tuple[int, int], str] = {}
    for row, line in enumerate(BeautifulSoup(html, "html.parser").find_all("tr")):
        column = 0
        for cell in line.find_all(["th", "td"]):
            while (row, column) in cells:
                column += 1
            text = " ".join(cell.get_text(" ").split()).replace("|", "\\|").replace("<", "\\<")
            for down in range(int(cell.get("rowspan", 1))):
                for right in range(int(cell.get("colspan", 1))):
                    # A heading counts for all its columns. A value is shown once, so nobody adds it up twice.
                    first = not down and not right
                    cells[row + down, column + right] = text if first or cell.name == "th" else ""
    height, width = (max(position[axis] for position in cells) + 1 for axis in (0, 1))
    lines = ["| " + " | ".join(cells.get((row, column), "") for column in range(width)) + " |" for row in range(height)]
    lines.insert(1, "|" + " --- |" * width)
    return "\n".join(lines)
