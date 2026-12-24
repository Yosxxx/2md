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
        (docs / "empty.txt", "No text found"),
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
