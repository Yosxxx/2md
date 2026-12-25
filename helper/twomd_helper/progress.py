"""Tells how far a PDF is, because long ones take minutes. MarkItDown does not report this itself."""

from collections.abc import Callable, Iterator
from contextlib import contextmanager
from contextvars import ContextVar

from markitdown.converter_utils import _pdf
from markitdown.converters import _pdf_converter

# MarkItDown reads all pages looking for tables. Without any, it reads them again as
# plain text, which takes about half as long as the first time.
FIRST_ROUND = 2 / 3


class _Reading:
    def __init__(self, report: Callable[[int], None]):
        self.report = report
        self.pages = 0
        self.has_tables = False
        self.percent = -1

    def at(self, share: float) -> None:
        # Never 100, because the file is not finished until its text is there.
        percent = min(99, int(share * 100))
        if percent > self.percent:
            self.percent = percent
            self.report(percent)


_reading: ContextVar[_Reading | None] = ContextVar("reading", default=None)


@contextmanager
def report_pages(report: Callable[[int], None] | None) -> Iterator[None]:
    """Call `report` with a rising percentage while a PDF is converted inside this block."""
    token = _reading.set(_Reading(report) if report else None)
    try:
        yield
    finally:
        _reading.reset(token)


def watch_pages() -> None:
    """Notice each finished page. The text that comes out stays the same."""
    if getattr(_pdf_converter, "watched", False):
        return

    find_tables = _pdf_converter._extract_form_content_from_words
    end_page = _pdf._BoundedTextConverter.end_page

    def first_round(page):
        found = find_tables(page)
        if reading := _reading.get():
            reading.pages = len(page.pdf.pages)
            reading.has_tables = reading.has_tables or found is not None
            reading.at(page.page_number / reading.pages * (1 if reading.has_tables else FIRST_ROUND))
        return found

    def second_round(self, page):
        number = self.pageno
        end_page(self, page)
        reading = _reading.get()
        if reading and reading.pages:
            reading.at(FIRST_ROUND + number / reading.pages * (1 - FIRST_ROUND))

    _pdf_converter._extract_form_content_from_words = first_round
    _pdf._BoundedTextConverter.end_page = second_round
    _pdf_converter.watched = True
