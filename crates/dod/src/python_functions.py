"""Counts the lines of each function in the files whose names come on the input.

A name ends with a zero byte. For each file one line of JSON says where each function
starts and how many lines of code its body holds, or why the file cannot be read.
"""

from __future__ import annotations

import ast
import io
import json
import sys
import tokenize

# A union of these would need Python 3.10 to be made.
FUNCTIONS = (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)


def comment_lines(text: str) -> set[int]:
    """Give the lines that hold a comment and nothing else."""
    tokens = tokenize.generate_tokens(io.StringIO(text).readline)
    comments = (token for token in tokens if token.type == tokenize.COMMENT)
    return {
        token.start[0] for token in comments if not token.line[: token.start[1]].strip()
    }


def first_and_last(
    function: ast.FunctionDef | ast.AsyncFunctionDef | ast.Lambda,
) -> tuple[int, int]:
    """Give the first and the last line of a body, without its docstring."""
    if isinstance(function, ast.Lambda):
        return function.body.lineno, function.body.end_lineno or 0
    body = function.body
    if ast.get_docstring(function, clean=False) is not None:
        body = body[1:]
    if not body:
        return 1, 0
    # A decorated function starts at its first decorator, above the line of its name.
    first = body[0]
    decorators = getattr(first, "decorator_list", [])
    start = min([first.lineno, *(one.lineno for one in decorators)])
    return start, body[-1].end_lineno or 0


def functions(source: bytes) -> list[tuple[int, int]]:
    """Give the line of each function and the lines of code in its body."""
    encoding, _ = tokenize.detect_encoding(io.BytesIO(source).readline)
    text = io.TextIOWrapper(io.BytesIO(source), encoding, newline=None).read()
    tree = ast.parse(text)
    lines = text.split("\n")
    comments = comment_lines(text)
    counted = [
        bool(line.strip()) and at not in comments for at, line in enumerate(lines, 1)
    ]
    found = []
    for node in ast.walk(tree):
        if isinstance(node, FUNCTIONS):
            first, last = first_and_last(node)
            found.append((node.lineno, sum(counted[first - 1 : last])))
    return sorted(found)


def main() -> None:
    """Answer for each file."""
    for name in sys.stdin.buffer.read().split(b"\0")[:-1]:
        answer: dict[str, object]
        try:
            with open(name, "rb") as file:
                answer = {"functions": functions(file.read())}
        except (OSError, SyntaxError, ValueError, LookupError, RecursionError) as why:
            answer = {"error": f"{type(why).__name__}: {why}"}
        print(json.dumps(answer), flush=True)


main()
