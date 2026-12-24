"""Talks to the real server process, the way Claude does."""

import json
import subprocess
import sys
from pathlib import Path

import pytest

from doc2md_helper.server import PART_SIZE

ROOT = Path(__file__).parents[1]


class Client:
    def __init__(self, settings: Path):
        self.process = subprocess.Popen(
            [sys.executable, "run.py", "mcp", "--settings", str(settings)],
            cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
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
def client(settings):
    client = Client(settings)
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
    assert failed and "outside the folders" in message
    failed, message = client.convert(path=str(docs / "nope.pdf"))
    assert failed and "File not found" in message


def test_folder_changes_apply_without_a_restart(client, settings, docs):
    settings.write_text('{"allowedFolders": []}')
    failed, message = client.convert(path=str(docs / "letter.docx"))
    assert failed and "No folders are allowed" in message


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
