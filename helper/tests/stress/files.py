"""Stress test: damaged, cut off, renamed and mixed up files through the real program.

    python files.py HELPER.EXE FOLDER [COUNT] [SEED]

FOLDER has documents of many kinds. The program may refuse a file, but it must never crash, hang or
print anything else than its messages.
"""

import json
import os
import random
import subprocess
import sys
import tempfile
import threading
import time
from collections import Counter
from pathlib import Path

LIMIT = 60  # seconds without a message


def damage(data: bytes, others: list[bytes], pick: random.Random) -> bytes:
    data = bytearray(data)
    if not data:
        return b""
    match pick.randrange(9):
        case 0:  # cut off
            return bytes(data[: pick.randrange(len(data))])
        case 1:  # the start is missing
            return bytes(data[pick.randrange(len(data)) :])
        case 2:  # single bytes
            for _ in range(pick.choice([1, 5, 50, 500])):
                data[pick.randrange(len(data))] = pick.randrange(256)
        case 3:  # a hole
            start = pick.randrange(len(data))
            data[start : start + 4096] = bytes(min(4096, len(data) - start))
        case 4:  # a part of another file
            other = pick.choice(others)
            start = pick.randrange(len(data))
            data[start:start] = other[: pick.randrange(1, 20_000)]
        case 5:  # numbers that are too large
            for _ in range(20):
                start = pick.randrange(len(data))
                data[start : start + 4] = b"\xff\xff\xff\x7f"
        case 6:  # a part twice
            start = pick.randrange(len(data))
            part = data[start : start + pick.randrange(1, 50_000)]
            data[start:start] = part * pick.randrange(1, 5)
        case 7:  # digits changed, which is where lengths and positions are written
            for place in [i for i, byte in enumerate(data[:200_000]) if 48 <= byte <= 57][:: pick.randrange(3, 40)]:
                data[place] = pick.randrange(48, 58)
        case 8:  # nothing: only the name will be wrong
            pass
    return bytes(data)


def inside(data: bytes, others: list[bytes], pick: random.Random) -> bytes:
    """Damage one part of a document that is a zip file, and pack it again."""
    import io
    import zipfile

    try:
        source = zipfile.ZipFile(io.BytesIO(data))
        names = [name for name in source.namelist() if name.endswith((".xml", ".rels", ".xhtml", ".opf"))]
        chosen = pick.choice(names)
        out = io.BytesIO()
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as target:
            for name in source.namelist():
                part = source.read(name)
                target.writestr(name, damage(part, others, pick) if name == chosen else part)
        return out.getvalue()
    except Exception:
        return damage(data, others, pick)


def main() -> int:
    helper, folder = sys.argv[1], Path(sys.argv[2])
    count, seed = int(sys.argv[3]) if len(sys.argv) > 3 else 500, int(sys.argv[4]) if len(sys.argv) > 4 else 1
    pick = random.Random(seed)
    files = [file for file in sorted(folder.rglob("*")) if file.is_file() and file.stat().st_size < 1_500_000]
    kinds = sorted({file.suffix for file in files})
    small = [file.read_bytes() for file in pick.sample(files, min(30, len(files)))]
    results, trouble = Counter(), []
    with tempfile.TemporaryDirectory() as place:
        todo = []
        for number in range(count):
            source = pick.choice([file for file in files if file.suffix == pick.choice(kinds)] or files)
            data = source.read_bytes()
            data = inside(data, small, pick) if data[:2] == b"PK" and pick.random() < 0.6 else damage(data, small, pick)
            suffix = pick.choice(kinds) if pick.random() < 0.15 else source.suffix
            file = Path(place) / f"{number}_{source.stem[:20]}{suffix}"
            file.write_bytes(data)
            todo.append(str(file))
        while todo:
            process = subprocess.Popen([helper, "batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            process.stdin.write(json.dumps(todo).encode() + b"\n")
            process.stdin.flush()
            last, stuck, done = [time.time()], [False], 0

            def watch(process=process, last=last, stuck=stuck):
                while process.poll() is None:
                    if time.time() - last[0] > LIMIT:
                        stuck[0] = True
                        process.kill()
                    time.sleep(0.5)

            threading.Thread(target=watch, daemon=True).start()
            for line in process.stdout:
                last[0] = time.time()
                message = json.loads(line)  # anything else is a mistake too
                if "text" in message or "error" in message:
                    done = message["index"] + 1
                    results["converted" if "text" in message else message["error"][:60]] += 1
            process.wait()
            if done >= len(todo):
                break
            bad = Path(todo[done])
            keep = Path(os.environ.get("KEEP", tempfile.gettempdir())) / f"trouble_{seed}_{bad.name}"
            keep.write_bytes(bad.read_bytes())
            trouble.append(("stuck" if stuck[0] else f"crash {process.returncode & 0xFFFFFFFF:#x}", str(keep)))
            todo = todo[done + 1 :]
    for what, number in results.most_common():
        print(f"{number:6} {what}")
    print("TROUBLE:" if trouble else "No crash and nothing stuck.", *trouble, sep="\n")
    return bool(trouble)


if __name__ == "__main__":
    sys.exit(main())
