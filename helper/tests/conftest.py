import json
import sys
import zipfile
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).parents[1]))


def _docx(path: Path, text: str) -> None:
    types = (
        '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
        '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        '<Default Extension="xml" ContentType="application/xml"/>'
        '<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>'
        "</Types>"
    )
    rels = (
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>'
        "</Relationships>"
    )
    body = (
        '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>'
        f"<w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:body></w:document>"
    )
    with zipfile.ZipFile(path, "w") as archive:
        archive.writestr("[Content_Types].xml", types)
        archive.writestr("_rels/.rels", rels)
        archive.writestr("word/document.xml", body)


def make_pdf(path: Path, *pages: str | list[tuple]) -> None:
    """One page for each argument: a line of text, or a list of (x, y, size, text).

    Words are placed apart without a space between them, as many real PDFs do.
    """
    kids = b" ".join(b"%d 0 R" % (4 + 2 * number) for number in range(len(pages)))
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [%s] /Count %d >>" % (kids, len(pages)),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]
    for number, page in enumerate(pages):
        lines = [(72, 720, 18, page)] if isinstance(page, str) else page
        stream = "\n".join(
            f"BT /F1 {size} Tf {x} {y} Td [({') -250 ('.join(text.split())})] TJ ET" for x, y, size, text in lines
        ).encode()
        objects.append(
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents %d 0 R "
            b"/Resources << /Font << /F1 3 0 R >> >> >>" % (5 + 2 * number)
        )
        objects.append(b"<< /Length %d >>\nstream\n%s\nendstream" % (len(stream), stream))
    out, offsets = b"%PDF-1.4\n", []
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += b"%d 0 obj\n%s\nendobj\n" % (number, body)
    start = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    out += b"".join(b"%010d 00000 n \n" % offset for offset in offsets)
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objects) + 1, start)
    path.write_bytes(out)


@pytest.fixture
def docs(tmp_path: Path) -> Path:
    """A folder with one small file of each main type."""
    import openpyxl
    from pptx import Presentation

    folder = tmp_path / "docs"
    folder.mkdir()
    _docx(folder / "letter.docx", "Hello from Word café 你好")
    make_pdf(folder / "report.pdf", "Hello from PDF")

    book = openpyxl.Workbook()
    book.active.append(["Fruit", "Count"])
    book.active.append(["Mango", 7])
    book.save(folder / "table.xlsx")

    deck = Presentation()
    slide = deck.slides.add_slide(deck.slide_layouts[5])
    slide.shapes.title.text = "Hello from PowerPoint"
    deck.save(folder / "slides.pptx")
    return folder


@pytest.fixture
def settings(tmp_path: Path, docs: Path) -> Path:
    path = tmp_path / "settings.json"
    path.write_text(json.dumps({"allowedFolders": [str(docs)]}), encoding="utf-8")
    return path
