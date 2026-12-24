import subprocess
import sys
from pathlib import Path

import pytest

from doc2md_helper.convert import convert_file
from doc2md_helper.errors import HelperError


@pytest.mark.parametrize(
    ("name", "expected"),
    [
        ("letter.docx", "Hello from Word café 你好"),
        ("report.pdf", "Hello from PDF"),
        ("table.xlsx", "| Mango | 7 |"),
        ("slides.pptx", "Hello from PowerPoint"),
    ],
)
def test_converts_the_main_types(docs, name, expected):
    assert expected in convert_file(docs / name)


@pytest.mark.parametrize("name", ["broken.pdf", "broken.docx", "broken.xlsx", "broken.pptx"])
def test_damaged_files_get_a_clear_message(docs, name):
    (docs / name).write_bytes(b"\x00\x01\x02 not a document \xff\xfe" * 50)
    with pytest.raises(HelperError):
        convert_file(docs / name)


def test_empty_folder_and_missing_files_get_a_clear_message(docs):
    (docs / "empty.txt").write_text("")
    (docs / "song.MP3").write_bytes(b"ID3")
    for path, words in [
        (docs / "song.MP3", "Audio and video files are not supported"),
        (docs / "empty.txt", "is empty"),
        (docs, "is a folder"),
        (docs / "nope.pdf", "File not found"),
    ]:
        with pytest.raises(HelperError, match=words):
            convert_file(path)


def test_command_line_prints_utf8(docs):
    root = Path(__file__).parents[1]
    run = lambda path: subprocess.run(
        [sys.executable, "run.py", "convert", str(path)], cwd=root, capture_output=True
    )
    good = run(docs / "letter.docx")
    assert good.returncode == 0
    assert "café 你好" in good.stdout.decode("utf-8")
    bad = run(docs / "nope.pdf")
    assert (bad.returncode, bad.stdout) == (2, b"")
    assert "File not found" in bad.stderr.decode("utf-8")


def test_excel_keeps_values_exact_and_skips_empty_cells(docs):
    import datetime

    import openpyxl

    book = openpyxl.Workbook()
    sheet = book.active
    sheet.title = "Numbers"
    sheet.append(["Name", None, "Value", "When"])
    sheet.append(["a|b", None, 0.123456789012, datetime.datetime(2026, 12, 25)])
    sheet.append([None, None, None, None])
    sheet.append(["two\nlines", None, 3.0, datetime.datetime(2026, 1, 2, 3, 4, 5)])
    book.create_sheet("Empty")
    book.save(docs / "exact.xlsx")
    assert convert_file(docs / "exact.xlsx") == (
        "## Numbers\n"
        "| Name | Value | When |\n"
        "| --- | --- | --- |\n"
        "| a\\|b | 0.123456789012 | 2026-12-25 |\n"
        "| two lines | 3 | 2026-01-02 03:04:05 |"
    )


def test_half_an_emoji_does_not_break_the_output(docs):
    (docs / "odd.ipynb").write_text(
        '{"cells": [{"cell_type": "markdown", "metadata": {}, "source": ["half \\ud83d emoji"]}],'
        ' "metadata": {}, "nbformat": 4, "nbformat_minor": 5}'
    )
    assert "half ? emoji" in convert_file(docs / "odd.ipynb")


def test_very_long_paths(docs):
    import os

    folder = docs
    while len(str(folder)) < 300:
        folder = folder / ("long folder name " * 3).strip()
    os.makedirs("\\\\?\\" + str(folder))
    with open("\\\\?\\" + str(folder / "deep.txt"), "w") as file:
        file.write("found me")
    assert convert_file(folder / "deep.txt") == "found me"


def test_excel_keeps_leading_zeros_and_words_like_na(docs):
    import openpyxl

    book = openpyxl.Workbook()
    book.active.append(["Phone", "Id", "Amount", "Code"])
    book.active.append(["081234567890", "3174012345678901", 1234567890.12, "NA"])
    book.active.append([None, None, 3, "None"])
    book.save(docs / "ids.xlsx")
    text = convert_file(docs / "ids.xlsx")
    assert "| 081234567890 | 3174012345678901 | 1234567890.12 | NA |" in text
    assert "|  |  | 3 | None |" in text


@pytest.mark.parametrize(
    ("content", "row"),
    [
        ("nama;harga;kota\nBudi;1,50;Jakarta\n", "| Budi | 1,50 | Jakarta |"),
        ('a,b\n"x, y",0812\n', "| x, y | 0812 |"),
        ("a\tb\n1,5\tz\n", "| 1,5 | z |"),
        ("only one column\nvalue\n", "| value |"),
    ],
)
def test_csv_separators(docs, content, row):
    (docs / "data.csv").write_text(content, encoding="utf-8")
    assert row in convert_file(docs / "data.csv")


@pytest.mark.parametrize("encoding", ["utf-8", "utf-8-sig", "utf-16", "utf-16-le", "cp1252"])
def test_text_encodings(docs, encoding):
    text = "Plain words first. " * 5000 + "Then a café, a naïve résumé and a señor from Zürich."
    (docs / "late.txt").write_bytes(text.encode(encoding))
    assert convert_file(docs / "late.txt").endswith("a café, a naïve résumé and a señor from Zürich.")


def test_short_text_with_emoji(docs):
    (docs / "party.txt").write_text("Emoji 😀 body 👨‍👩‍👧", encoding="utf-8")
    assert convert_file(docs / "party.txt") == "Emoji 😀 body 👨‍👩‍👧"


def test_bars_in_tables_and_word_files_with_large_media(docs):
    import os
    import zipfile

    (docs / "table.html").write_text("<table><tr><th>A</th><th>B</th></tr><tr><td>a|b</td><td>c</td></tr></table>")
    assert "| a\\|b | c |" in convert_file(docs / "table.html")
    with zipfile.ZipFile(docs / "letter.docx", "a") as archive:
        archive.writestr("word/media/video.mp4", os.urandom(40 * 1024 * 1024))
    assert "Hello from Word" in convert_file(docs / "letter.docx")


def test_zip_files(docs):
    import zipfile

    with zipfile.ZipFile(docs / "mixed.zip", "w") as archive:
        archive.write(docs / "letter.docx", "letter.docx")
        archive.writestr("app.exe", b"MZ" + bytes(range(256)))
    text = convert_file(docs / "mixed.zip")
    assert "Hello from Word" in text and "[Not converted: app.exe]" in text
    assert str(docs) not in text and "`mixed.zip`" in text

    with zipfile.ZipFile(docs / "bad.zip", "w") as archive:
        archive.writestr("app.exe", b"MZ" + bytes(range(256)))
    with pytest.raises(HelperError, match="Nothing in this zip"):
        convert_file(docs / "bad.zip")
    with zipfile.ZipFile(docs / "bomb.zip", "w", zipfile.ZIP_DEFLATED) as archive:
        archive.writestr("zeros.txt", bytes(200 * 1024 * 1024))
    with pytest.raises(HelperError):
        convert_file(docs / "bomb.zip")


@pytest.mark.parametrize(
    ("text", "encoding"),
    [("Café", "cp1252"), ("21.5°C,£3", "cp1252"), ("名前と住所を書いてください", "shift_jis"), ("Привет, как дела сегодня?", "cp1251")],
)
def test_short_old_encodings(docs, text, encoding):
    (docs / "short.txt").write_bytes(text.encode(encoding))
    assert convert_file(docs / "short.txt") == text


def test_small_files_that_unpack_to_something_huge(docs):
    import zipfile

    for name in ["table.xlsx", "slides.pptx", "letter.docx"]:
        with zipfile.ZipFile(docs / name, "a", zipfile.ZIP_DEFLATED) as archive:
            archive.writestr("extra.xml", b"A" * (60 * 1024 * 1024))
        with pytest.raises(HelperError, match="too large"):
            convert_file(docs / name)


def test_old_formats_say_what_to_do(docs):
    (docs / "old.doc").write_bytes(b"\xd0\xcf\x11\xe0")
    with pytest.raises(HelperError, match="save it as .docx"):
        convert_file(docs / "old.doc")
