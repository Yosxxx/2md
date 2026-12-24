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
