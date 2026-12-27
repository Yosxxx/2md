"""Command line.

`convert FILE` prints Markdown, `batch` converts many files for the app window,
and `mcp` runs the server for AI apps.
"""

import argparse
import io
import logging
import os
import sys
from pathlib import Path

from . import __version__
from .errors import HelperError


def _only_our_output() -> io.BufferedIOBase:
    """Keep what libraries print and log away from the results."""
    output = sys.stdout.buffer
    sys.stdout = io.StringIO()
    logging.disable()
    return output


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="2md-helper")
    parser.add_argument("--version", action="version", version=__version__)
    commands = parser.add_subparsers(dest="command", required=True)

    convert = commands.add_parser("convert", help="print a file as Markdown")
    convert.add_argument("file", type=Path)

    commands.add_parser("batch", help="convert the files listed on stdin (used by the app)")

    mcp = commands.add_parser("mcp", help="run the MCP server on stdin/stdout")
    # Not used any more, but AI apps that were connected by 2md 0.1.0 still send it.
    mcp.add_argument("--settings", help=argparse.SUPPRESS)

    args = parser.parse_args(argv)

    if args.command == "mcp":
        from .server import create_server

        create_server().run()
        # The app that started us is gone. Do not finish work nobody will read.
        sys.stdout.flush()
        os._exit(0)

    output = _only_our_output()
    if args.command == "batch":
        from .batch import run

        return run(output)

    from .convert import convert_file

    try:
        text = convert_file(args.file)
    except HelperError as exc:
        sys.stderr.buffer.write(str(exc).encode("utf-8"))
        return 2
    # Bytes, because the Windows console encoding cannot hold every character.
    output.write(text.encode("utf-8"))
    output.flush()
    return 0


if __name__ == "__main__":
    sys.exit(main())
