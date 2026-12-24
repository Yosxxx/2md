import os
import subprocess
from pathlib import Path

import pytest

from doc2md_helper.access import check_allowed, load_allowed_folders, parse_location
from doc2md_helper.errors import HelperError


def test_allows_files_inside_and_blocks_files_outside(docs, tmp_path):
    secret = tmp_path / "secret.txt"
    secret.write_text("secret")
    sibling = tmp_path / "docs-private"
    sibling.mkdir()
    (sibling / "a.txt").write_text("secret")

    inside = docs / "report.pdf"
    assert check_allowed(inside, [docs]) == Path(os.path.realpath(inside))
    for path in [secret, docs / ".." / "secret.txt", sibling / "a.txt"]:
        with pytest.raises(HelperError, match="outside the folders"):
            check_allowed(path, [docs])


def test_no_folders_means_no_access(docs):
    with pytest.raises(HelperError, match="outside the folders"):
        check_allowed(docs / "report.pdf", [])


@pytest.mark.skipif(os.name != "nt", reason="Windows junctions")
def test_a_link_cannot_lead_outside(docs, tmp_path):
    private = tmp_path / "private"
    private.mkdir()
    (private / "a.txt").write_text("secret")
    link = docs / "link"
    subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(private)], check=True, capture_output=True)
    with pytest.raises(HelperError, match="outside the folders"):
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


def test_settings_file_problems(tmp_path, docs):
    path = tmp_path / "s.json"
    assert load_allowed_folders(path) == []
    path.write_text('\ufeff{"allowedFolders": ["relative", "/", "\\\\", 5, "' + str(docs).replace("\\", "\\\\") + '"]}', encoding="utf-8")
    assert load_allowed_folders(path) == [docs]
    path.write_text("{oops")
    with pytest.raises(HelperError, match="could not be read"):
        load_allowed_folders(path)
