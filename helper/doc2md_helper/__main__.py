"""Command line: `convert FILE` prints Markdown, `mcp` runs the server for Claude."""

import argparse
import sys
from pathlib import Path

from . import __version__
from .errors import HelperError


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="doc2md-helper")
    parser.add_argument("--version", action="version", version=__version__)
    commands = parser.add_subparsers(dest="command", required=True)

    convert = commands.add_parser("convert", help="print a file as Markdown")
    convert.add_argument("file", type=Path)

    mcp = commands.add_parser("mcp", help="run the MCP server on stdin/stdout")
    mcp.add_argument("--settings", type=Path, required=True)

    args = parser.parse_args(argv)

    if args.command == "mcp":
        from .server import create_server

        create_server(args.settings).run()
        return 0

    from .convert import convert_file

    try:
        text = convert_file(args.file)
    except HelperError as exc:
        sys.stderr.buffer.write(str(exc).encode("utf-8"))
        return 2
    # Bytes, because the Windows console encoding cannot hold every character.
    sys.stdout.buffer.write(text.encode("utf-8"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
