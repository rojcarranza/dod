"""Prints the lines that coverage.py noted, by file, from the notes in a folder."""

import importlib
import json
import os
import sys

del sys.path[0]
coverage = importlib.import_module("coverage")

ran: dict[str, set[int]] = {}
for name in os.listdir(sys.argv[1]):
    notes = coverage.CoverageData(os.path.join(sys.argv[1], name))
    try:
        notes.read()
        for file in notes.measured_files():
            ran.setdefault(file, set()).update(notes.lines(file) or [])
    except coverage.CoverageException:
        # A process that was ended while it wrote leaves half a file, whose lines read as untested.
        continue
print(json.dumps({file: sorted(lines) for file, lines in ran.items()}))
