"""The MCP server that AI apps start and talk to over stdin and stdout."""

import logging
import os
import threading
from collections import OrderedDict
from collections.abc import Callable
from concurrent.futures import Future
from pathlib import Path

import anyio
import anyio.to_thread
from mcp.server.mcpserver import MCPServer
from mcp.server.mcpserver.exceptions import ToolError
from mcp.types import ToolAnnotations

from . import APP_NAME, __version__
from .access import NO_FOLDERS, check_allowed, load_allowed_folders, parse_location
from .convert import convert_file
from .errors import HelperError
from .paths import to_system
from .search import find_files as search_files

logger = logging.getLogger(__name__)

# AI apps refuse very large tool results, so long documents are sent in parts.
PART_SIZE = 60_000
MAX_AT_ONCE = 4
KEPT_DOCUMENTS = 4

Version = tuple[int, int]


class DocumentReader:
    def __init__(self, settings_path: Path):
        self._settings_path = settings_path
        self._lock = threading.Lock()
        # Keeps recent results, so reading a long file in parts converts it once.
        self._recent: OrderedDict[Path, tuple[Version, Future[str]]] = OrderedDict()
        # The version of each long file whose first part was sent.
        self._started: dict[Path, Version] = {}

    def _folders(self) -> list[Path]:
        folders = load_allowed_folders(self._settings_path)
        if not folders:
            raise HelperError(NO_FOLDERS)
        return folders

    def find(self, name: str) -> str:
        return search_files(self._folders(), name)

    def read(self, location: str, offset: int = 0) -> str:
        path = check_allowed(parse_location(location), self._folders())
        try:
            info = os.stat(to_system(path))
        except OSError as exc:
            raise HelperError(f"File not found: {path}") from exc
        version = (info.st_mtime_ns, info.st_size)

        if offset > 0 and self._started.get(path, version) != version:
            raise HelperError("The file has changed since you read the first part. Start again with offset=0.")

        text = self._convert(path, version)
        if offset < 0 or offset >= len(text):
            raise HelperError(f"offset must be between 0 and {len(text) - 1}.")
        end = min(offset + PART_SIZE, len(text))
        part = text[offset:end]
        if end < len(text):
            if offset == 0:
                self._started[path] = version
            part += (
                f"\n\n[Showing characters {offset}-{end} of {len(text)}. "
                f"To read on, call this tool again with offset={end}.]"
            )
        return part

    def _convert(self, path: Path, version: Version) -> str:
        with self._lock:
            known = self._recent.get(path)
            if known and known[0] == version:
                self._recent.move_to_end(path)
                result, mine = known[1], False
            else:
                result, mine = Future(), True
                self._recent[path] = (version, result)
                while len(self._recent) > KEPT_DOCUMENTS:
                    self._recent.popitem(last=False)
        # Someone else asked for the same file first, so wait for that result.
        if not mine:
            return result.result()
        try:
            text = convert_file(path)
        except BaseException as exc:
            with self._lock:
                if self._recent.get(path) == (version, result):
                    del self._recent[path]
            result.set_exception(exc)
            raise
        result.set_result(text)
        return text


def create_server(settings_path: Path) -> MCPServer:
    server = MCPServer(APP_NAME, version=__version__)
    reader = DocumentReader(settings_path)
    limiter = anyio.CapacityLimiter(MAX_AT_ONCE)
    read_only = ToolAnnotations(readOnlyHint=True, openWorldHint=False)

    async def run(work: Callable[..., str], *args) -> str:
        try:
            # Abandoned on cancel, so a cancelled request does not hold up the next one.
            return await anyio.to_thread.run_sync(work, *args, abandon_on_cancel=True, limiter=limiter)
        except HelperError as exc:
            raise ToolError(str(exc)) from exc
        except Exception as exc:
            logger.exception("Unexpected problem")
            raise ToolError(f"{APP_NAME} had an unexpected problem ({type(exc).__name__}).") from exc

    # structured_output would send every document twice.
    @server.tool(annotations=read_only, structured_output=False)
    async def convert_to_markdown(path: str, offset: int = 0) -> str:
        """Read a document on the user's computer and return its text as Markdown.

        Use this instead of reading PDF or Office files directly. Works with PDF, Word,
        Excel, PowerPoint, Outlook .msg, EPUB, HTML, CSV, JSON, XML, ZIP and text files.
        Only folders the user allowed can be read.

        Args:
            path: Full path to the file, for example C:\\Users\\me\\report.pdf.
                Use find_files first if you do not know it.
            offset: Where to continue in a long document. Start with 0.
        """
        return await run(reader.read, path, offset)

    @server.tool(annotations=read_only, structured_output=False)
    async def find_files(name: str = "") -> str:
        """List documents on the user's computer, newest first, with their full paths.

        Searches the folders the user allowed and everything inside them.

        Args:
            name: Words from the file name, for example "invoice march" or "*.pdf".
                Leave it empty to list all documents.
        """
        return await run(reader.find, name)

    return server
