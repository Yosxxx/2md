import zipfile

import pytest
from conftest import make_pdf

from twomd_helper import convert
from twomd_helper.convert import convert_file
from twomd_helper.errors import HelperError

SENTENCE = "The new schedule would reduce waiting times for most visitors this year."
PROSE = [(72, 720, 16, "Background"), (72, 690, 9, SENTENCE), (72, 679, 9, "It also keeps the cost low.")]
TABLE = [
    (72 + 150 * column, 720 - 20 * row, 9, text)
    for row, cells in enumerate([("Region", "Sales", "Growth"), ("North", "007", "5.1%"), ("South", "395", "2.2%")])
    for column, text in enumerate(cells)
]


def test_words_stay_apart_when_another_page_has_a_table(tmp_path):
    make_pdf(tmp_path / "a.pdf", PROSE, TABLE)
    text = convert_file(tmp_path / "a.pdf")
    assert SENTENCE + " It also keeps the cost low." in text
    assert "# Background\n" in text


def test_tables(tmp_path):
    make_pdf(tmp_path / "a.pdf", TABLE)
    text = convert_file(tmp_path / "a.pdf")
    assert "| Region | Sales | Growth |" in text and "| North | 007 | 5.1% |" in text


def test_lines_that_repeat_on_every_page_are_kept(tmp_path):
    # It could be the only place with the number of an invoice.
    make_pdf(tmp_path / "a.pdf", *[[(72, 770, 9, "Invoice 4711"), *PROSE]] * 3)
    assert convert_file(tmp_path / "a.pdf").count("Invoice 4711") == 3


def test_tables_with_merged_headings_become_markdown():
    from twomd_helper.pdf import plain_tables

    text = (
        "Before\n\n<table>\n<tr>\n<th rowspan=\"2\">Region</th>\n<th colspan=\"2\">2026</th>\n</tr>\n"
        "<tr>\n<th>Q1</th>\n<th>Q2</th>\n</tr>\n"
        "<tr>\n<td>A|B &lt;x&gt;</td>\n<td colspan=\"2\">007</td>\n</tr>\n</table>\n\nAfter <td>"
    )
    assert plain_tables(text) == (
        "Before\n\n| Region | 2026 | 2026 |\n| --- | --- | --- |\n| Region | Q1 | Q2 |\n"
        "| A\\|B \\<x> | 007 |  |\n\nAfter <td>"
    )


def test_pdf_in_a_zip(tmp_path):
    make_pdf(tmp_path / "a.pdf", PROSE, TABLE)
    with zipfile.ZipFile(tmp_path / "all.zip", "w") as archive:
        archive.write(tmp_path / "a.pdf", "a.pdf")
    assert SENTENCE in convert_file(tmp_path / "all.zip")


def test_more_pages_than_the_usual_limit(tmp_path):
    make_pdf(tmp_path / "a.pdf", *[f"Page number {number}" for number in range(1, 1102)])
    assert "Page number 1101" in convert_file(tmp_path / "a.pdf")


def test_pdf_without_text_says_so(tmp_path):
    make_pdf(tmp_path / "a.pdf", [])
    with pytest.raises(HelperError, match="No text found"):
        convert_file(tmp_path / "a.pdf")


def test_too_large(tmp_path, monkeypatch):
    make_pdf(tmp_path / "a.pdf", PROSE)
    monkeypatch.setattr(convert, "MAX_PDF", 100)
    with pytest.raises(HelperError, match="too large"):
        convert_file(tmp_path / "a.pdf")
