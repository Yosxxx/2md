"""Excel and CSV files, written straight to Markdown tables.

MarkItDown reads Excel with pandas and goes through HTML. That takes minutes for large
sheets and changes values: 0812 becomes 812, long numbers are rounded, "NA" becomes NaN.
It also only splits CSV files at commas. The layout here is the same as MarkItDown's:
a heading and a table for each sheet.
"""

import csv
import io
import re
from collections import Counter
from collections.abc import Iterable, Iterator
from datetime import date, datetime, time
from typing import Any, BinaryIO

from markitdown import DocumentConverter, DocumentConverterResult, StreamInfo

XLSX = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
XLS = ("application/vnd.ms-excel", "application/excel")


def _cell(value: Any) -> str:
    if value is None or value != value:  # NaN is the only value unequal to itself
        return ""
    if isinstance(value, bool):
        return "TRUE" if value else "FALSE"
    if isinstance(value, float) and value.is_integer() and abs(value) < 1e21:
        return str(int(value))
    if isinstance(value, datetime):
        return str(value.date() if value.time() == time() else value.replace(microsecond=0))
    if isinstance(value, (date, time)):
        return value.isoformat()
    return " ".join(str(value).replace("|", "\\|").split())


def _table(rows: Iterable[Iterable[Any]]) -> str:
    cells = [[_cell(value) for value in row] for row in rows]
    cells = [row for row in cells if any(row)]
    if not cells:
        return ""
    used = [index for index in range(max(map(len, cells))) if any(index < len(row) and row[index] for row in cells)]
    lines = ["| " + " | ".join(row[index] if index < len(row) else "" for index in used) + " |" for row in cells]
    lines.insert(1, "|" + " --- |" * len(used))
    return "\n".join(lines)


def _xlsx(stream: BinaryIO) -> Iterator[tuple[str, Iterable]]:
    import openpyxl

    book = openpyxl.load_workbook(stream, read_only=True, data_only=True)
    try:
        for sheet in book.worksheets:
            # Some programs save a wrong size, which would hide rows.
            sheet.reset_dimensions()
            hidden = "" if sheet.sheet_state == "visible" else " (hidden)"
            yield sheet.title + hidden, sheet.iter_rows(values_only=True)
    finally:
        book.close()


def _xls(stream: BinaryIO) -> Iterator[tuple[str, Iterable]]:
    import xlrd

    def value(cell, datemode: int) -> Any:
        if cell.ctype == xlrd.XL_CELL_DATE:
            return xlrd.xldate_as_datetime(cell.value, datemode)
        if cell.ctype == xlrd.XL_CELL_BOOLEAN:
            return bool(cell.value)
        if cell.ctype == xlrd.XL_CELL_ERROR:
            return xlrd.error_text_from_code.get(cell.value, "#ERROR")
        return cell.value

    # Without a logfile, xlrd prints its warnings between the results.
    book = xlrd.open_workbook(file_contents=stream.read(), logfile=io.StringIO())
    for sheet in book.sheets():
        rows = (sheet.row(number) for number in range(sheet.nrows))
        yield sheet.name + (" (hidden)" if sheet.visibility else ""), ([value(cell, book.datemode) for cell in row] for row in rows)


class SheetConverter(DocumentConverter):
    def accepts(self, file_stream: BinaryIO, stream_info: StreamInfo, **kwargs: Any) -> bool:
        kind = (stream_info.mimetype or "").lower()
        return (stream_info.extension or "").lower() in (".xlsx", ".xls") or kind.startswith((XLSX, *XLS))

    def convert(self, file_stream: BinaryIO, stream_info: StreamInfo, **kwargs: Any) -> DocumentConverterResult:
        start = file_stream.tell()
        is_zip = file_stream.read(2) == b"PK"
        file_stream.seek(start)
        parts = []
        for name, rows in _xlsx(file_stream) if is_zip else _xls(file_stream):
            table = _table(rows)
            if table:
                parts.append(f"## {name}\n{table}")
        return DocumentConverterResult(markdown="\n\n".join(parts))


def _delimiter(text: str) -> str:
    """The separator that splits the first lines into the most even columns."""
    sample = text[:20_000].splitlines()[:50]

    def score(delimiter: str) -> tuple[float, int]:
        widths = [len(row) for row in csv.reader(sample, delimiter=delimiter) if row]
        if not widths or widths[0] < 2:
            return (0, 0)
        return (Counter(widths)[widths[0]] / len(widths), widths[0])

    # max keeps the first of equals, so a comma wins a tie.
    return max(",;\t|", key=score)


class CsvConverter(DocumentConverter):
    def accepts(self, file_stream: BinaryIO, stream_info: StreamInfo, **kwargs: Any) -> bool:
        return (stream_info.extension or "").lower() in (".csv", ".tsv")

    def convert(self, file_stream: BinaryIO, stream_info: StreamInfo, **kwargs: Any) -> DocumentConverterResult:
        text = file_stream.read().decode(stream_info.charset or "utf-8").lstrip("\ufeff")
        # Excel writes the separator on a line of its own in some countries.
        first = re.match(r"sep=(.)\r?\n", text)
        delimiter = first[1] if first else _delimiter(text)
        rows = csv.reader(io.StringIO(text[first.end() :] if first else text, newline=""), delimiter=delimiter)
        return DocumentConverterResult(markdown=_table(rows))
