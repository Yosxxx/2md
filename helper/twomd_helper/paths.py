"""Windows stops at 260 characters in a path unless it starts with a special prefix."""

import os

_LONG = "\\\\?\\"


def to_system(path: str | os.PathLike) -> str:
    """The form to give to Windows. Only long local paths change."""
    text = os.fspath(path)
    if len(text) >= 240 and text[1:3] == ":\\":
        return _LONG + text
    return text


def to_display(path: str | os.PathLike) -> str:
    """The form people know, without the prefix."""
    text = os.fspath(path)
    if text.startswith(_LONG) and text[5:7] == ":\\":
        return text[len(_LONG) :]
    return text
