"""The MCP server that Claude starts and talks to over stdin and stdout."""

from pathlib import Path

import anyio.to_thread
from mcp.server.mcpserver import MCPServer
from mcp.server.mcpserver.exceptions import ToolError

from . import APP_NAME
from .access import check_allowed, load_allowed_folders, parse_location
from .convert import convert_file
from .errors import HelperError

# Claude refuses very large tool results, so long documents are sent in parts.
PART_SIZE = 60_000


class DocumentReader:
    def __init__(self, settings_path: Path):
        self._settings_path = settings_path
        self._last: tuple[tuple, str] | None = None

    def read(self, location: str, offset: int = 0) -> str:
        folders = load_allowed_folders(self._settings_path)
        path = check_allowed(parse_location(location), folders)
        text = self._convert(path)

        if offset < 0 or offset >= len(text):
            raise HelperError(f"offset must be between 0 and {len(text) - 1}.")
        end = min(offset + PART_SIZE, len(text))
        part = text[offset:end]
        if end < len(text):
            part += (
                f"\n\n[Showing characters {offset}-{end} of {len(text)}. "
                f"To read on, call this tool again with offset={end}.]"
            )
        return part

    def _convert(self, path: Path) -> str:
        # Keep the last result, so reading a long file in parts converts it once.
        try:
            info = path.stat()
        except OSError as exc:
            raise HelperError(f"File not found: {path}") from exc
        key = (path, info.st_mtime_ns, info.st_size)
        if self._last is None or self._last[0] != key:
            self._last = (key, convert_file(path))
        return self._last[1]


def create_server(settings_path: Path) -> MCPServer:
    server = MCPServer(APP_NAME)
    reader = DocumentReader(settings_path)

    @server.tool()
    async def convert_to_markdown(path: str, offset: int = 0) -> str:
        """Read a document on the user's computer and return its text as Markdown.

        Works with PDF, Word, Excel, PowerPoint, Outlook .msg, EPUB, HTML, CSV,
        JSON, XML, ZIP and text files. Only folders the user allowed can be read.

        Args:
            path: Full path to the file, for example C:\\Users\\me\\report.pdf
            offset: Where to continue in a long document. Start with 0.
        """
        try:
            return await anyio.to_thread.run_sync(reader.read, path, offset)
        except HelperError as exc:
            raise ToolError(str(exc)) from exc

    return server
