"""Gathers the licence texts of the Python packages and fonts we ship into LICENSES/."""

import re
from importlib.metadata import distribution
from pathlib import Path

ROOT = Path(__file__).parents[1]
LICENSE_FILE = re.compile(r"(licen[cs]e|copying|notice|authors)", re.IGNORECASE)


def home_page(package) -> str:
    urls = package.metadata.get_all("Project-URL") or []
    return package.metadata.get("Home-page") or (urls[0].split(",", 1)[1].strip() if urls else "")


def package_text(name: str) -> str:
    package = distribution(name)
    meta = package.metadata
    kind = meta.get("License-Expression") or meta.get("License") or "see below"
    title = f"{meta['Name']} {package.version} ({kind.splitlines()[0][:80]})"
    texts = [
        path.locate().read_text(encoding="utf-8", errors="replace").strip()
        for path in package.files or []
        if ".dist-info" in str(path)
        and LICENSE_FILE.search(str(path).split(".dist-info", 1)[1])
        and path.locate().is_file()
    ]
    return "\n\n".join([f"{'=' * 78}\n{title}\n{'=' * 78}", *(texts or [f"No licence file in the package. {home_page(package)}".strip()])])


def main() -> None:
    lines = (ROOT / "helper" / "requirements.txt").read_text(encoding="utf-8").splitlines()
    names = [line.split("==")[0].strip() for line in lines if "==" in line]
    out = ROOT / "LICENSES" / "python-packages.txt"
    texts = [package_text(name) for name in names]
    out.write_text("\n\n\n".join(texts) + "\n", encoding="utf-8", newline="\n")
    missing = [text.splitlines()[1] for text in texts if "No licence file in the package." in text]
    print(f"{len(names)} packages, {len(missing)} without a licence file: {missing}")

    font = ROOT / "node_modules/@fontsource-variable/geist/LICENSE"
    (ROOT / "LICENSES" / "geist-font-OFL.txt").write_bytes(font.read_bytes())


if __name__ == "__main__":
    main()
