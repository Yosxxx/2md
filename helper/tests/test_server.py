"""Talks to the real server process, the way Claude does."""

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest

from twomd_helper.server import PART_SIZE

ROOT = Path(__file__).parents[1]


class Client:
    def __init__(self, home: Path, *arguments: str):
        self.process = subprocess.Popen(
            [sys.executable, "run.py", "mcp", *arguments],
            cwd=ROOT, env={**os.environ, "TWOMD_HOME": str(home)}, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        )
        self.id = 0
        self.request("initialize", {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "test", "version": "1"},
        })
        self.send({"method": "notifications/initialized"})

    def send(self, message: dict) -> None:
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}).encode() + b"\n")
        self.process.stdin.flush()

    def request(self, method: str, params: dict) -> dict:
        self.id += 1
        self.send({"id": self.id, "method": method, "params": params})
        while True:
            reply = json.loads(self.process.stdout.readline())
            if reply.get("id") == self.id:
                return reply

    def convert(self, **arguments) -> tuple[bool, str]:
        return self.call("convert_to_markdown", arguments)

    def call(self, name: str, arguments: dict) -> tuple[bool, str]:
        reply = self.request("tools/call", {"name": name, "arguments": arguments})
        result = reply["result"]
        return bool(result.get("isError")), result["content"][0]["text"]


@pytest.fixture
def client(docs):
    client = Client(docs)
    yield client
    client.process.stdin.close()
    client.process.wait(timeout=20)


def test_lists_the_tools_and_reads_a_file(client, docs):
    tools = client.request("tools/list", {})["result"]["tools"]
    assert [tool["name"] for tool in tools] == ["convert_to_markdown", "find_files"]
    assert client.convert(path=str(docs / "letter.docx")) == (False, "Hello from Word café 你好")


def test_finds_a_file_and_then_reads_it(client, docs):
    failed, listing = client.call("find_files", {"name": "letter"})
    assert not failed and len(listing.splitlines()) == 1
    path = listing.split(" (changed ")[0]
    assert client.convert(path=path) == (False, "Hello from Word café 你好")


def test_errors_reach_claude_in_plain_words(client, docs, tmp_path):
    (tmp_path / "secret.txt").write_text("secret")
    failed, message = client.convert(path=str(tmp_path / "secret.txt"))
    assert failed and "cannot be read by AI apps" in message
    failed, message = client.convert(path=str(docs / "nope.pdf"))
    assert failed and "File not found" in message


def test_apps_that_were_connected_by_the_first_version_still_work(docs, tmp_path):
    client = Client(docs, "--settings", str(tmp_path / "settings.json"))
    assert client.convert(path=str(docs / "letter.docx")) == (False, "Hello from Word café 你好")
    client.process.stdin.close()
    client.process.wait(timeout=20)


def test_long_documents_come_in_parts(client, docs):
    text = "".join(f"line {n}\n" for n in range(12_000))
    (docs / "long.txt").write_text(text, newline="")

    # Follow the instructions in each reply, as Claude would.
    collected, offset = "", 0
    while offset is not None:
        failed, part = client.convert(path=str(docs / "long.txt"), offset=offset)
        assert not failed
        body, note, rest = part.partition("\n\n[Showing characters")
        assert len(body) <= PART_SIZE
        collected += body
        offset = int(rest.split("offset=")[1].split(".")[0]) if note else None
    assert collected == text

    failed, message = client.convert(path=str(docs / "long.txt"), offset=len(text))
    assert failed and "offset must be between" in message


def test_a_changed_file_is_not_mixed(client, docs):
    (docs / "long.txt").write_text("old " * 30_000)
    client.convert(path=str(docs / "long.txt"))
    (docs / "long.txt").write_text("new " * 30_001)
    failed, message = client.convert(path=str(docs / "long.txt"), offset=PART_SIZE)
    assert failed and "has changed" in message
    assert client.convert(path=str(docs / "long.txt"))[1].startswith("new ")


def test_a_slow_file_does_not_block_others(client, docs):
    import openpyxl

    book = openpyxl.Workbook(write_only=True)
    sheet = book.create_sheet()
    for n in range(25_000):
        sheet.append([n, "some text here", n / 7, "more", "and more"])
    book.save(docs / "slow.xlsx")
    ask = lambda id, name: client.send({"id": id, "method": "tools/call", "params": {
        "name": "convert_to_markdown", "arguments": {"path": str(docs / name)}}})
    ask(100, "slow.xlsx")
    ask(101, "letter.docx")
    assert json.loads(client.process.stdout.readline())["id"] == 101
    assert json.loads(client.process.stdout.readline())["id"] == 100


def test_tools_say_they_only_read(client):
    for tool in client.request("tools/list", {})["result"]["tools"]:
        assert tool["annotations"]["readOnlyHint"] is True
