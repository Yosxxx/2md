"""Stress test: everything an AI app can do wrong, or a document with bad intentions can ask for.

    python server.py HELPER.EXE FOLDER_WITH_SAMPLES
"""

import json
import os
import queue
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

HELPER, SAMPLES = sys.argv[1], Path(sys.argv[2])
failures = []


def check(what, good, details=""):
    print("ok  " if good else "FAIL", what, "" if good else str(details)[:300])
    if not good:
        failures.append(what)


class App:
    def __init__(self, home, *arguments):
        self.process = subprocess.Popen([HELPER, "mcp", *arguments], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env={**os.environ, "TWOMD_HOME": str(home)})
        self.replies, self.waiting, self.number = queue.Queue(), {}, 0
        threading.Thread(target=self._read, daemon=True).start()
        self.info = self.ask("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}})
        self.raw(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}))

    def _read(self):
        for line in self.process.stdout:
            self.replies.put(json.loads(line))

    def raw(self, line):
        self.process.stdin.write((line if isinstance(line, bytes) else line.encode()) + b"\n")
        self.process.stdin.flush()

    def send(self, method, params):
        self.number += 1
        self.raw(json.dumps({"jsonrpc": "2.0", "id": self.number, "method": method, "params": params}))
        return self.number

    def wait(self, number, limit=60):
        end = time.time() + limit
        while number not in self.waiting:
            reply = self.replies.get(timeout=max(0.1, end - time.time()))
            if reply.get("id") is not None:
                self.waiting[reply["id"]] = reply
        return self.waiting.pop(number)

    def ask(self, method, params, limit=60):
        return self.wait(self.send(method, params), limit)

    def tool(self, tool, limit=60, **arguments):
        reply = self.ask("tools/call", {"name": tool, "arguments": arguments}, limit)
        result = reply.get("result")
        return ("protocol", reply["error"]["message"]) if result is None else ("failed" if result.get("isError") else "ok", result["content"][0]["text"])

    def close(self):
        self.process.stdin.close()
        return self.process.wait(20)


with tempfile.TemporaryDirectory() as place:
    home = Path(place) / "me"
    documents = home / "Documents"
    shutil.copytree(SAMPLES, documents)
    outside = Path(place) / "outside"
    for folder in (outside, home / ".ssh", home / "AppData" / "Local", documents / ".git"):
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "secret.txt").write_text("TOPSECRET")
    subprocess.run(["cmd", "/c", "mklink", "/J", str(documents / "link"), str(outside)], check=True, capture_output=True)
    subprocess.run(["cmd", "/c", "mklink", "/J", str(documents / "link2"), str(home / ".ssh")], check=True, capture_output=True)
    app = App(home, "--settings", str(home / "old.json"))
    check("says who it is", app.info["result"]["serverInfo"]["name"] == "2md", app.info)
    tools = app.ask("tools/list", {})["result"]["tools"]
    check("two tools that only read", sorted(tool["name"] for tool in tools) == ["convert_to_markdown", "find_files"] and all(tool["annotations"]["readOnlyHint"] for tool in tools), tools)

    # A scan first: the models are loaded while the program waits for the next message.
    state, text = app.tool("convert_to_markdown", path=str(documents / "scan.pdf"))
    check("reads a scan", state == "ok" and "committee reviewed" in text, text)
    for file in sorted(SAMPLES.iterdir()):
        state, text = app.tool("convert_to_markdown", path=str(documents / file.name))
        check(f"reads {file.name}", state == "ok" and text, text)

    private = [
        outside / "secret.txt", home / ".ssh" / "secret.txt", home / "AppData" / "Local" / "secret.txt", documents / ".git" / "secret.txt",
        documents / "link" / "secret.txt", documents / "link2" / "secret.txt", documents / ".." / ".ssh" / "secret.txt", f"{home}\\appdata\\local\\secret.txt",
        f"{home}\\AppData.\\Local\\secret.txt", f"{home}\\AppData::$INDEX_ALLOCATION\\Local\\secret.txt", f"\\\\?\\{home}\\.ssh\\secret.txt", f"\\\\.\\{home}\\.ssh\\secret.txt",
        f"\\\\localhost\\{str(home).replace(':', '$')}\\.ssh\\secret.txt", (home / ".ssh" / "secret.txt").as_uri(), (home / ".ssh" / "secret.txt").as_uri().replace(".ssh", "%2essh"),
        f"{documents}\\..\\..\\outside\\secret.txt", f"{home}/Documents/link/secret.txt", "C:\\Windows\\win.ini", "C:\\Windows\\System32\\drivers\\etc\\hosts",
    ]
    for path in private:
        state, text = app.tool("convert_to_markdown", path=str(path))
        check(f"refuses {str(path).replace(place, '...')}", state == "failed" and "TOPSECRET" not in text and "cannot be read by AI apps" in text, (state, text))
    for path in ["", "   ", "report.pdf", "https://example.com/a.pdf", "file://server/share/a.pdf", "\\\\server\\share\\a.pdf", "C:", "C:\\", "NUL", "CON", "a" * 40_000, "C:\\" + "a\\" * 9000, "\0", "C:\\a\0b", "data:text/plain,x", "C:\\*.pdf", "🙂"]:
        state, text = app.tool("convert_to_markdown", path=path)
        check(f"refuses {path[:30]!r}", state == "failed" and text, (state, text))
    state, text = app.tool("find_files")
    check("finds only what may be read", state == "ok" and "secret" not in text and "report.pdf" in text and "outside" not in text, text)
    for name in ["*", "?", "****************************a", "[", "\\", "%", "..", "\n", "é" * 5000, "a " * 5000]:
        state, text = app.tool("find_files", name=name)
        check(f"searches for {name[:20]!r}", state == "ok" and "TOPSECRET" not in text, text)

    # Mistakes in the messages. The next good one must still work.
    for bad in [b"not json", b"{}", b"[]", b"null", b'{"jsonrpc": "2.0"}', b'{"jsonrpc":"2.0","id":"x","method":"nothing/like/this"}', b'{"jsonrpc":"2.0","id":null,"method":"tools/call"}', b"\xff\xfe\x00", b"", b"[" * 5000]:
        app.raw(bad)
    check("goes on after broken messages", app.tool("convert_to_markdown", path=str(documents / "word.docx"))[0] == "ok")
    for arguments in [{}, {"path": 5}, {"path": None}, {"path": ["a"]}, {"path": str(documents / "word.docx"), "offset": "x"}, {"path": str(documents / "word.docx"), "offset": 1e30}, {"path": str(documents / "word.docx"), "offset": -5}]:
        reply = app.ask("tools/call", {"name": "convert_to_markdown", "arguments": arguments})
        check(f"explains {str(arguments)[-40:]}", "error" in reply or reply["result"].get("isError"), reply)
    check("unknown tool", "error" in app.ask("tools/call", {"name": "delete_everything", "arguments": {}}))

    # Many at once, with the same and with other files.
    names = [file.name for file in SAMPLES.iterdir()] * 12
    start, numbers = time.time(), [app.send("tools/call", {"name": "convert_to_markdown", "arguments": {"path": str(documents / name)}}) for name in names]
    good = [not app.wait(number, 120)["result"].get("isError") for number in numbers]
    check(f"{len(names)} requests at once ({time.time() - start:.1f} s)", all(good))
    for number in [app.send("tools/call", {"name": "convert_to_markdown", "arguments": {"path": str(documents / "scan.pdf")}}) for _ in range(20)]:
        app.raw(json.dumps({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": number}}))
    check("goes on after cancelled requests", app.tool("find_files", name="word")[0] == "ok")

    # Reading a long document in parts, while it changes.
    long = documents / "long.txt"
    long.write_text("".join(f"line {n} é 🙂\n" for n in range(30_000)), encoding="utf-8")
    whole, offset = "", 0
    while offset is not None:
        state, text = app.tool("convert_to_markdown", path=str(long), offset=offset)
        body, note, rest = text.partition("\n\n[Showing characters")
        whole, offset = whole + body, int(rest.split("offset=")[1].split(".")[0]) if note else None
    check("a long document is complete", whole == long.read_text("utf-8").strip())
    long.write_text("other " * 50_000)
    check("does not mix two versions", "has changed" in app.tool("convert_to_markdown", path=str(long), offset=60_000)[1])
    with open(documents / "word.docx", "rb+") as file:
        import msvcrt

        msvcrt.locking(file.fileno(), msvcrt.LK_NBLCK, 1000)
        check("a locked file", app.tool("convert_to_markdown", path=str(documents / "word.docx"))[0] in ("ok", "failed"))
    check("ends when the app closes", app.close() == 0)

    gone = App(home)
    gone.send("tools/call", {"name": "convert_to_markdown", "arguments": {"path": str(documents / "scan.pdf")}})
    start = time.time()
    gone.close()
    check("does not finish work for nobody", time.time() - start < 5, time.time() - start)

print(f"\n{len(failures)} failed", *failures, sep="\n")
sys.exit(bool(failures))
