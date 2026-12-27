import ctypes
import os
import subprocess
from pathlib import Path

import pytest

from twomd_helper.access import check_allowed, parse_location, places
from twomd_helper.errors import HelperError


def test_allows_files_inside_and_blocks_files_outside(docs, tmp_path):
    secret = tmp_path / "secret.txt"
    secret.write_text("secret")
    sibling = tmp_path / "docs-private"
    sibling.mkdir()
    (sibling / "a.txt").write_text("secret")

    inside = docs / "report.pdf"
    assert check_allowed(inside, [docs]) == Path(os.path.realpath(inside))
    for path in [secret, docs / ".." / "secret.txt", sibling / "a.txt"]:
        with pytest.raises(HelperError, match="cannot be read by AI apps"):
            check_allowed(path, [docs])


PRIVATE = [
    ".ssh/id.txt", ".env", "AppData/Local/a.txt", "appdata/Roaming/a.txt", "$Recycle.Bin/a.txt", "sub/.git/config",
    "Windows/a.txt", "Program Files/a.txt", "ProgramData/a.txt",
]


@pytest.mark.parametrize("name", PRIVATE)
def test_private_places_are_refused_whether_they_exist_or_not(docs, name):
    messages = []
    for exists in (False, True):
        if exists:
            (docs / name).parent.mkdir(parents=True, exist_ok=True)
            (docs / name).write_text("secret")
        with pytest.raises(HelperError, match="cannot be read by AI apps") as problem:
            check_allowed(docs / name, [docs])
        messages.append(str(problem.value))
    assert messages[0] == messages[1]


def test_other_spellings_of_a_private_place_are_refused(docs):
    private = docs / "AppData"
    private.mkdir()
    (private / "a.txt").write_text("secret")
    (docs / "notes.txt").write_text("fine")
    short = ctypes.create_unicode_buffer(1000)
    ctypes.windll.kernel32.GetShortPathNameW(str(private), short, 1000)
    names = [
        "AppData./a.txt", "AppData /a.txt", "APPDATA/a.txt", "sub/../AppData/a.txt", "AppData::$INDEX_ALLOCATION/a.txt",
        "AppData:$I30:$INDEX_ALLOCATION/a.txt", "notes.txt:hidden", f"{Path(short.value).name}/a.txt",
    ]
    for path in [*(f"{docs}\\{name}" for name in names), f"\\\\?\\{private}\\a.txt"]:
        with pytest.raises(HelperError, match="cannot be read by AI apps"):
            check_allowed(Path(path), [docs])


def test_a_link_cannot_lead_to_a_private_place(docs):
    private = docs / "AppData"
    private.mkdir()
    (private / "a.txt").write_text("secret")
    subprocess.run(["cmd", "/c", "mklink", "/J", str(docs / "link"), str(private)], check=True, capture_output=True)
    with pytest.raises(HelperError, match="cannot be read by AI apps"):
        check_allowed(docs / "link" / "a.txt", [docs])


def test_looks_in_the_user_folder_and_on_other_drives_but_not_on_the_network(monkeypatch):
    monkeypatch.delenv("TWOMD_HOME", raising=False)
    system = Path.home().drive
    kinds = {f"{system}\\": 3, "Q:\\": 3, "R:\\": 2, "S:\\": 4, "T:\\": 5}
    monkeypatch.setattr(os, "listdrives", lambda: list(kinds))
    monkeypatch.setattr(ctypes.windll.kernel32, "GetDriveTypeW", kinds.get)
    assert places() == [Path.home(), Path("Q:\\"), Path("R:\\")]
    with pytest.raises(HelperError):
        check_allowed(Path("S:\\a.pdf"), places())


@pytest.mark.skipif(os.name != "nt", reason="Windows junctions")
def test_a_link_cannot_lead_outside(docs, tmp_path):
    private = tmp_path / "private"
    private.mkdir()
    (private / "a.txt").write_text("secret")
    link = docs / "link"
    subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(private)], check=True, capture_output=True)
    with pytest.raises(HelperError, match="cannot be read by AI apps"):
        check_allowed(link / "a.txt", [docs])


@pytest.mark.skipif(os.name != "nt", reason="Windows paths")
def test_network_paths_are_refused_without_contacting_them(docs, monkeypatch):
    looked_up = []
    real = os.path.realpath
    monkeypatch.setattr(os.path, "realpath", lambda p, **k: looked_up.append(str(p)) or real(p, **k))
    for path in [r"\\server\share\a.pdf", r"\\?\UNC\server\share\a.pdf", r"\\.\pipe\x", "NUL"]:
        with pytest.raises(HelperError):
            check_allowed(Path(path), [docs])
    assert not [p for p in looked_up if p.startswith("\\\\")]


@pytest.mark.skipif(os.name != "nt", reason="Windows paths")
def test_case_and_slashes_do_not_matter(docs):
    path = Path(str(docs / "report.pdf").upper().replace("\\", "/"))
    check_allowed(path, [docs])


def test_only_local_files_are_accepted(docs):
    file = docs / "my report.pdf"
    assert parse_location(file.as_uri()) == file
    assert parse_location(f' "{file}" ') == file
    for bad in ["https://example.com/a.pdf", "data:text/plain,hi", "file://server/a.pdf", "a.pdf", "  "]:
        with pytest.raises(HelperError):
            parse_location(bad)
