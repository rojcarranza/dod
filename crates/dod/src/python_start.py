"""Watches every Python that the tests start, from before its first import.

dod puts this file on the search path as `sitecustomize`. It notes each file of the
project that runs from outside dod's copy, and has coverage.py note the lines that run.
"""

from __future__ import annotations

import importlib.machinery
import importlib.util
import json
import os
import sys
import tempfile
from typing import Any

HERE = os.path.dirname(os.path.abspath(__file__))
INSTALLED = {"site-packages", "dist-packages"}


class Outside:
    """Tells the files of the project that stand outside the copy."""

    def __init__(self, told: dict[str, Any]) -> None:
        """Take the places and the names that dod wrote down."""
        self.copy, self.project = told["places"]
        self.tracked = set(told["tracked"])
        self.modules: dict[str, str] = {
            f"{os.sep}{name}": file for name, file in told["modules"].items()
        }
        self.temporary = os.path.realpath(tempfile.gettempdir())
        self.library = os.path.dirname(os.path.realpath(os.__file__))
        self.known: set[str] = set()
        self.notes = os.path.join(HERE, "outside", str(os.getpid()))

    def name(self, path: str) -> str | None:
        """Give the tracked file that a path stands for, where it is outside the copy."""
        if is_below(path, self.copy):
            return None
        below = os.path.relpath(path, self.project)
        if below in self.tracked:
            return below
        # `pkg/a.py` of the project may be `/elsewhere/pkg/a.py`: a whole install, or another
        # working copy that an editable one points to.
        at = path.find(os.sep)
        while at >= 0:
            name = self.modules.get(path[at:])
            # `logging` of Python's own library is no file of a project that has one by that name.
            if (
                name is not None
                and path[:at] != self.library
                and (self.is_place(path[:at]) or self.is_imported(path, at))
            ):
                return name
            at = path.find(os.sep, at + 1)
        return None

    def is_place(self, folder: str) -> bool:
        """Tell whether packages are imported from a folder that no test made."""
        if os.path.basename(folder) in INSTALLED:
            return True
        # What a test wrote for itself may have any name.
        return folder in sys.path and not is_below(folder, self.temporary)

    def is_imported(self, path: str, at: int) -> bool:
        """Tell whether Python took a file for the module that its path names from there on.

        An editable install may bring it through a finder, with no folder on `sys.path`.
        """
        if is_below(path, self.temporary):
            return False
        name = path[at + 1 :].removesuffix(".py").removesuffix(f"{os.sep}__init__")
        name = name.replace(os.sep, ".")
        # One that is started with `-m` stands there by another name.
        for module in (sys.modules.get(name), sys.modules.get("__main__")):
            spec = getattr(module, "__spec__", None)
            if spec is not None and spec.name == name and spec.origin:
                return os.path.realpath(spec.origin) == path
        return False

    def hook(self, event: str, given: tuple[object, ...]) -> None:
        """Look at each file whose code is about to run."""
        if event != "exec":
            return
        path = getattr(given[0], "co_filename", "")
        if path in self.known or not path.endswith(".py"):
            return
        self.known.add(path)
        name = self.name(os.path.realpath(path))
        if name is not None:
            # At once, since a process may end without a word.
            with open(self.notes, "a", encoding="utf-8") as notes:
                notes.write(json.dumps([name, path]) + "\n")


def is_below(path: str, folder: str) -> bool:
    """Tell whether a path stands in a folder."""
    return path.startswith(folder + os.sep)


def watch() -> None:
    """Start what dod asked for."""
    with open(os.path.join(HERE, "told.json"), encoding="utf-8") as file:
        told = json.load(file)
    sys.addaudithook(Outside(told).hook)
    if "COVERAGE_PROCESS_START" in os.environ:
        if importlib.util.find_spec("coverage") is None:
            sys.path.extend(told["coverage"])
        importlib.import_module("coverage").process_startup()


def go_on() -> None:
    """Run the `sitecustomize` that this one stands before, as one that a system brings."""
    places = [os.path.realpath(one or ".") for one in sys.path]
    # Only what comes later: the watcher of another dod hands on too, and two that each take the
    # other in never end.
    last = max((at for at, one in enumerate(places) if one == HERE), default=-1)
    spec = importlib.machinery.PathFinder.find_spec(
        "sitecustomize", sys.path[last + 1 :]
    )
    if spec is not None and spec.loader is not None:
        spec.loader.exec_module(importlib.util.module_from_spec(spec))


watch()
go_on()
