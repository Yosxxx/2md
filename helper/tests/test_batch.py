"""Runs the real batch process, the way the app does."""

import json
import subprocess
import sys
import zipfile
from pathlib import Path

import pytest

from doc2md_helper import batch
from doc2md_helper.convert import convert_file
from doc2md_helper.errors import HelperError

from conftest import make_pdf

ROOT = Path(__file__).parents[1]


def start(paths: list) -> subprocess.Popen:
    process = subprocess.Popen(
        [sys.executable, "run.py", "batch"], cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE
    )
    process.stdin.write(json.dumps([str(path) for path in paths]).encode() + b"\n")
    process.stdin.flush()
    return process


def test_a_folder_and_a_bad_file(docs):
    bad = docs.parent / "bad.bin"
    bad.write_bytes(bytes(range(256)) * 20)
    process = start([docs, bad, docs / "letter.docx"])
    messages = [json.loads(line) for line in process.stdout]
    assert process.wait(timeout=20) == 0

    files = messages[0]["files"]
    assert [Path(file).name for file in files] == ["letter.docx", "report.pdf", "slides.pptx", "table.xlsx", "bad.bin"]
    results = {message["index"]: message for message in messages[1:] if len(message) == 2}
    assert results[0]["text"] == "Hello from Word café 你好"
    assert "Hello from PDF" in results[1]["text"]
    assert "error" in results[4]


@pytest.mark.parametrize("columns", [1, 3])
def test_pdf_reports_how_far_it_is(tmp_path, columns):
    file = tmp_path / "long.pdf"
    make_pdf(file, "Some text", pages=20, columns=columns)
    process = start([file])
    messages = [json.loads(line) for line in process.stdout]
    assert process.wait(timeout=20) == 0

    percents = [message["percent"] for message in messages if "percent" in message]
    assert percents == sorted(set(percents))
    assert percents[-1] == 99
    # Plain text is read twice, and both rounds count.
    assert len(percents) == (40 if columns == 1 else 20)
    assert messages[-1]["text"] == convert_file(file)


def test_pdfs_in_a_zip_do_not_report(tmp_path):
    make_pdf(tmp_path / "a.pdf", "Some text", pages=3)
    with zipfile.ZipFile(tmp_path / "all.zip", "w") as archive:
        archive.write(tmp_path / "a.pdf", "a.pdf")
        archive.write(tmp_path / "a.pdf", "b.pdf")
    percents = []
    assert "Some text" in convert_file(tmp_path / "all.zip", percents.append)
    assert percents == []


def test_stops_when_the_app_is_gone(docs):
    for n in range(300):
        (docs / f"{n}.xlsx").write_bytes((docs / "table.xlsx").read_bytes())
    process = start([docs])
    process.stdout.readline()
    process.stdin.close()
    process.stdout.close()
    assert process.wait(timeout=20) != 0


def test_limits(docs, tmp_path, monkeypatch):
    empty = tmp_path / "empty"
    empty.mkdir()
    with pytest.raises(HelperError, match="no documents"):
        batch.expand([str(empty)])
    monkeypatch.setattr(batch, "MAX_FILES", 3)
    with pytest.raises(HelperError, match="up to 3 at a time"):
        batch.expand([str(docs)])
