"""Runs the real batch process, the way the app does."""

import json
import subprocess
import sys
import zipfile
from pathlib import Path

import pytest

from twomd_helper import batch
from twomd_helper.convert import convert_file
from twomd_helper.errors import HelperError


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
