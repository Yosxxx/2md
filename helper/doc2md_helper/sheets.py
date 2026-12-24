"""Excel files, written straight to Markdown tables.

MarkItDown goes through HTML, which takes minutes for large sheets, rounds numbers and
fills empty cells with "NaN". This gives the same layout: a heading and a table per sheet.
"""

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
    if isinstance(value, float) and value.is_integer() and abs(value) < 1e15:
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
            yield sheet.title, sheet.iter_rows(values_only=True)
    finally:
        book.close()


def _xls(stream: BinaryIO) -> Iterator[tuple[str, Iterable]]:
    import pandas

    for name, sheet in pandas.read_excel(stream, sheet_name=None, header=None, engine="xlrd").items():
        yield str(name), sheet.astype(object).itertuples(index=False, name=None)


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
