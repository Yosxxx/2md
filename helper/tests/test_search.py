import os
import subprocess

import pytest

from doc2md_helper import search
from doc2md_helper.search import find_files


def names(text: str) -> list[str]:
    return [os.path.basename(line.split(" (changed ")[0]) for line in text.splitlines() if " (changed " in line]


def test_newest_first_and_only_documents(docs):
    (docs / "app.exe").write_bytes(b"MZ")
    (docs / "~$letter.docx").write_bytes(b"lock")
    for age, name in enumerate(["report.pdf", "letter.docx", "table.xlsx", "slides.pptx"]):
        os.utime(docs / name, (1_700_000_000 - age, 1_700_000_000 - age))
    assert names(find_files([docs])) == ["report.pdf", "letter.docx", "table.xlsx", "slides.pptx"]


def test_every_word_must_match(docs):
    sub = docs / "2026"
    sub.mkdir()
    (sub / "Invoice March.pdf").write_bytes(b"x")
    (sub / "Invoice April.pdf").write_bytes(b"x")
    assert names(find_files([docs], "march INVOICE")) == ["Invoice March.pdf"]
    assert "No documents match" in find_files([docs], "nothing like this")


def test_skips_hidden_folders_links_and_repeats(docs, tmp_path):
    for name in [".git", "node_modules"]:
        (docs / name).mkdir()
        (docs / name / "hidden.txt").write_text("x")
    if os.name == "nt":
        private = tmp_path / "private"
        private.mkdir()
        (private / "secret.txt").write_text("x")
        subprocess.run(["cmd", "/c", "mklink", "/J", str(docs / "link"), str(private)], check=True, capture_output=True)
    sub = docs / "sub"
    sub.mkdir()
    (sub / "once.txt").write_text("x")
    assert names(find_files([docs, sub], ".txt")) == ["once.txt"]


def test_long_lists_and_slow_searches_say_so(docs, monkeypatch):
    for n in range(60):
        (docs / f"note {n}.txt").write_text("x")
    text = find_files([docs], "note")
    assert len(names(text)) == 50 and "60 documents match" in text
    monkeypatch.setattr(search, "MAX_SECONDS", -1)
    assert "took too long" in find_files([docs])
