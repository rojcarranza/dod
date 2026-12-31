"""Says what the files whose names come on the input hold of tests, and which lines are code.

A name ends with a zero byte. For each file one line of JSON names its skips, its
silenced checks, its functions and its statements, or why the file cannot be read.
"""

from __future__ import annotations

import ast
import io
import json
import re
import sys
import tokenize
from collections.abc import Iterator, Sequence
from typing import Any

# Where the reason stands among the arguments without a name, if one may.
SKIPS: dict[str, int | None] = {
    "pytest.mark.skip": 0,
    "pytest.mark.skipif": None,
    "pytest.mark.xfail": None,
    "pytest.skip": 0,
    "pytest.xfail": 0,
    "unittest.SkipTest": 0,
    "unittest.expectedFailure": None,
    "unittest.skip": 0,
    "unittest.skipIf": 1,
    "unittest.skipUnless": 1,
}
# It holds where a module is not there, which is its reason as well.
OF_A_MODULE = "pytest.importorskip"
# Their own arguments say when they hold.
CONDITIONAL = {"pytest.mark.skipif", "unittest.skipIf", "unittest.skipUnless"}
# A test that is expected to fail runs all the same, so it needs no condition.
EXPECTED = {"pytest.mark.xfail", "pytest.xfail", "unittest.expectedFailure"}
RETRIES = {"flaky.flaky", "pytest.mark.flaky"}
STARTS = re.compile(
    r"subprocess\.(Popen|run|call|check_call|check_output|getoutput|getstatusoutput)"
    r"|os\.(popen|system|posix_spawnp?|spawn\w+|exec\w+)"
    r"|asyncio\.create_subprocess_(exec|shell)|pexpect\.spawn|pty\.spawn"
)
SLEEPS = {"asyncio.sleep", "time.sleep"}
FAILS = {"pytest.deprecated_call", "pytest.fail", "pytest.raises", "pytest.warns"}
UNCHECKED = {"typing.no_type_check", "typing_extensions.no_type_check"}
# The comments that silence a check, each with whether it counts for the whole file. The group
# holds what it silences, one by one.
SILENCES = (
    (
        r"#\s*(?:ruff|flake8)\s*:\s*noqa(?:\s*:\s*([A-Z]+[0-9]+(?:[,\s]+[A-Z]+[0-9]+)*))?",
        True,
    ),
    (r"#\s*ruff\s*:\s*file-ignore\s*\[([^\]]*)\]", True),
    (r"#\s*ruff\s*:\s*(?:disable|ignore)\s*\[([^\]]*)\]", False),
    (r"#\s*noqa\b(?:\s*:\s*([A-Z]+[0-9]+(?:[,\s]+[A-Z]+[0-9]+)*))?", False),
    (r"#\s*type:\s*ignore(?:\s*\[([^\]]*)\])?", False),
    (r"#\s*mypy:\s*(.+)", True),
    (r"#\s*(?:fmt|yapf):\s*(?:off|skip|disable)\b", False),
    # ruff obeys these of isort's too. It takes the last from anywhere in a comment and whatever
    # follows it, so the first counts for the whole file only where it opens the comment.
    (r"^#\s*(?:ruff\s*:\s*)?isort\s*:\s*skip_file\b", True),
    (r"#\s*(?:ruff\s*:\s*)?isort\s*:\s*(?:off|split)\b", False),
    (
        r"^(?!#\s*(?:ruff\s*:\s*)?isort\s*:\s*skip_file\b).*?isort\s*:\s*skip\w*",
        False,
    ),
)
WHOLE = "the whole file"

Place = dict[str, Any]


def read(source: bytes) -> str:
    """Give the text as Python reads it, with one kind of line end."""
    encoding, _ = tokenize.detect_encoding(io.BytesIO(source).readline)
    return io.TextIOWrapper(io.BytesIO(source), encoding, newline=None).read()


def place(what: str, at: int, on: str, lacks: str | None = None) -> Place:
    """Note something that the source holds."""
    return {"what": " ".join(what.split()), "at": at, "on": on, "lacks": lacks}


def silenced(text: str, comments: dict[int, tuple[int, str]]) -> list[Place]:
    """Give each check that a comment silences."""
    lines = text.split("\n")
    found: list[Place] = []
    for at, (column, comment) in comments.items():
        own = lines[at - 1][:column].strip()
        below = (
            line.strip()
            for line in lines[at:]
            if line.strip() and not line.strip().startswith("#")
        )
        for pattern, is_whole in SILENCES:
            for match in re.finditer(pattern, comment, re.IGNORECASE):
                on = WHOLE if is_whole else own or next(below, WHOLE)
                found.extend(place(what, at, on) for what in each(match))
    return found


def each(match: re.Match[str]) -> Iterator[str]:
    """Write the comment once for each check that it names."""
    whole = match.group(0)
    named = match.group(1) if match.re.groups else None
    if named is None:
        yield whole
        return
    start, end = (at - match.start() for at in match.span(1))
    # A value of mypy's may hold commas between quotes.
    for one in re.findall(r'(?:"[^"]*"|[^,"])+', named):
        if one.strip():
            yield whole[:start] + one.strip() + whole[end:]


def is_constant(node: ast.AST) -> bool:
    """Tell whether a condition is the same in every run."""
    if isinstance(node, ast.Constant) and isinstance(node.value, str):
        # pytest evaluates one that is a text.
        try:
            node = ast.parse(node.value, mode="eval")
        except SyntaxError:
            return True
    changing = (ast.Name, ast.Attribute, ast.Call)
    return not any(isinstance(one, changing) for one in ast.walk(node))


def is_empty(node: ast.AST | None) -> bool:
    """Tell whether a reason is none."""
    return node is None or (
        isinstance(node, ast.Constant) and not str(node.value or "").strip()
    )


class Reader(ast.NodeVisitor):
    """Finds the skips, the retries and what each function does."""

    def __init__(self, text: str) -> None:
        """Start at the top of a file."""
        self.text = text
        self.skips: list[Place] = []
        self.retries: list[Place] = []
        self.unchecked: list[Place] = []
        self.functions: list[dict[str, Any]] = []
        self.imported: dict[str, str] = {}
        self.path: list[str] = []
        self.on = WHOLE
        self.around: list[dict[str, Any]] = []
        self.may_not_run = False
        # Whether a class around the function holds tests, and nothing but classes stands around it.
        self.may_be_test = True

    def visit_Import(self, node: ast.Import) -> None:
        """Know the names of modules."""
        for one in node.names:
            name = one.name if one.asname else one.name.split(".")[0]
            self.imported[one.asname or name] = name

    def visit_ImportFrom(self, node: ast.ImportFrom) -> None:
        """Know the names that come out of modules."""
        for one in node.names:
            if one.name == "*" and node.module == "pytest":
                for name in ("fail", "importorskip", "mark", "raises", "skip", "xfail"):
                    self.imported[name] = f"pytest.{name}"
            elif node.module and not node.level:
                self.imported[one.asname or one.name] = f"{node.module}.{one.name}"

    def dotted(self, node: ast.AST) -> str:
        """Give the whole name of what `a.b.c` leads to, whatever it was imported as."""
        names = []
        while isinstance(node, ast.Attribute):
            names.append(node.attr)
            node = node.value
        if not isinstance(node, ast.Name):
            return ".".join(["", *reversed(names)])
        names.append(self.imported.get(node.id, node.id))
        return ".".join(reversed(names))

    def visit_ClassDef(self, node: ast.ClassDef) -> None:
        """Read a class, whose marks count for each of its tests."""
        bases = [self.dotted(one) for one in node.bases]
        holds_tests = node.name.startswith("Test") or any(
            "TestCase" in one for one in bases
        )
        self.within(node, f"class {node.name}", self.may_be_test and holds_tests)

    def visit_FunctionDef(self, node: ast.FunctionDef | ast.AsyncFunctionDef) -> None:
        """Read a function, which is a test by its name and its place."""
        function: dict[str, Any] = {
            "path": [*self.path, node.name],
            "at": node.lineno,
            "is_test": self.may_be_test and node.name.startswith("test"),
            "asserts": False,
            "checks": False,
            # A test gets a fixture by its name.
            "mentions": {one.arg for one in [*node.args.args, *node.args.kwonlyargs]},
            "sleeps": [],
            "starts": [],
        }
        self.functions.append(function)
        self.around.append(function)
        self.within(node, f"def {node.name}", may_be_test=False)
        self.around.pop()

    visit_AsyncFunctionDef = visit_FunctionDef

    def within(self, node: Any, on: str, may_be_test: bool) -> None:
        """Read what a class or a function holds."""
        before = (self.on, self.may_not_run, self.may_be_test)
        self.on = on
        for one in node.decorator_list:
            if self.dotted(one) in UNCHECKED:
                self.unchecked.append(place(f"@{self.source(one)}", one.lineno, on))
            self.visit(one)
        self.may_not_run, self.may_be_test = False, may_be_test
        self.path.append(node.name)
        for field, value in ast.iter_fields(node):
            if field != "decorator_list":
                for one in value if isinstance(value, list) else [value]:
                    if isinstance(one, ast.AST):
                        self.visit(one)
        self.path.pop()
        self.on, self.may_not_run, self.may_be_test = before

    def branch(
        self,
        conditions: Sequence[ast.AST],
        always: Sequence[ast.AST],
        perhaps: Sequence[ast.AST],
    ) -> None:
        """Read what runs each time, and then what a condition decides on."""
        for one in always:
            self.visit(one)
        before = self.may_not_run
        self.may_not_run = before or not all(map(is_constant, conditions))
        for one in perhaps:
            self.visit(one)
        self.may_not_run = before

    def visit_If(self, node: ast.If | ast.While) -> None:
        """Read what a condition decides on."""
        self.branch([node.test], [node.test], [*node.body, *node.orelse])

    visit_While = visit_If

    def visit_IfExp(self, node: ast.IfExp) -> None:
        """Read what a condition decides on within an expression."""
        self.branch([node.test], [node.test], [node.body, node.orelse])

    def visit_BoolOp(self, node: ast.BoolOp) -> None:
        """Read what `and` and `or` may leave out."""
        self.branch(node.values[:1], node.values[:1], node.values[1:])

    def visit_ExceptHandler(self, node: ast.ExceptHandler) -> None:
        """Read what only an error brings about."""
        before, self.may_not_run = self.may_not_run, True
        # A type of error that stands there skips nothing.
        for one in node.body:
            self.visit(one)
        self.may_not_run = before

    def visit_Match(self, node: Any) -> None:
        """Read the cases of a value."""
        self.branch([node.subject], [node.subject], node.cases)

    def visit_Assert(self, node: ast.Assert) -> None:
        """Note that a function fails when something is wrong."""
        self.note("asserts")
        self.generic_visit(node)

    def visit_Raise(self, node: ast.Raise) -> None:
        """Note that a function fails by itself."""
        self.note("checks")
        self.generic_visit(node)

    def note(self, what: str) -> None:
        """Set what each function around this place does."""
        for function in self.around:
            function[what] = True

    def visit_Assign(self, node: ast.Assign) -> None:
        """Find what keeps pytest from taking a function or a class for a test."""
        for one in node.targets:
            name = (
                one.attr if isinstance(one, ast.Attribute) else getattr(one, "id", "")
            )
            if (
                name == "__test__"
                and is_constant(node.value)
                and not node_value(node.value)
            ):
                on = self.dotted(one).rpartition(".")[0] or self.on
                self.skips.append(
                    place(self.source(node), node.lineno, on, "a condition")
                )
        self.generic_visit(node)

    def visit_Name(self, node: ast.Name) -> None:
        """Look at a name that stands alone."""
        self.named(node, None)

    def visit_Attribute(self, node: ast.Attribute) -> None:
        """Look at a name with dots, once as a whole."""
        self.named(node, None)
        inner: ast.AST = node
        while isinstance(inner, ast.Attribute):
            inner = inner.value
        if not isinstance(inner, ast.Name):
            self.visit(inner)

    def visit_Call(self, node: ast.Call) -> None:
        """Look at a call with what it is given."""
        self.named(node.func, node)
        inner: ast.AST = node.func
        while isinstance(inner, ast.Attribute):
            inner = inner.value
        if not isinstance(inner, ast.Name):
            self.visit(inner)
        for one in [*node.args, *node.keywords]:
            self.visit(one)

    def named(self, node: ast.AST, call: ast.Call | None) -> None:
        """Note what a name stands for, and what it does where it is called."""
        name = self.dotted(node)
        last = name.rpartition(".")[2]
        for function in self.around:
            function["mentions"].add(last)
        whole = call or node
        at = getattr(whole, "lineno", 1)
        if name == "unittest.case.SkipTest" or last == "skipTest" and call:
            name = "unittest.SkipTest"
        if name in RETRIES:
            self.retries.append(place(self.source(whole), at, self.on))
        elif name in SKIPS or name == OF_A_MODULE and call:
            lacks = self.lacks(name, call)
            self.skips.append(place(self.source(whole), at, self.on, lacks))
        elif name in FAILS or last.lower().startswith("assert"):
            self.note("asserts")
        elif call:
            self.does(name, call)

    def does(self, name: str, call: ast.Call) -> None:
        """Note a call that waits, or that starts a program."""
        if name in SLEEPS and any(
            isinstance(one, ast.Constant) and one.value for one in call.args
        ):
            what = "sleeps"
        elif STARTS.fullmatch(name):
            what = "starts"
            if name.endswith((".check_call", ".check_output")) or any(
                one.arg == "check" and node_value(one.value) for one in call.keywords
            ):
                self.note("checks")
        else:
            return
        for function in self.around:
            function[what].append(call.lineno)

    def lacks(self, name: str, call: ast.Call | None) -> str | None:
        """Say what a skip leaves out."""
        if name == OF_A_MODULE:
            return None
        given = list(call.args) if call else []
        named = {one.arg: one.value for one in call.keywords} if call else {}
        place = SKIPS[name]
        reason = named.get("reason", named.get("msg"))
        if reason is None and place is not None and len(given) > place:
            reason = given[place]
        if is_empty(reason):
            return "a reason"
        if name in EXPECTED:
            return None
        if name in CONDITIONAL:
            conditions = given[:1] if name.startswith("unittest") else given
            conditions += [value for key, value in named.items() if key == "condition"]
            holds = not all(map(is_constant, conditions))
        else:
            holds = self.may_not_run
        return None if holds else "a condition"

    def source(self, node: ast.AST) -> str:
        """Give a part of the text as it is written."""
        return ast.get_source_segment(self.text, node) or ""


def node_value(node: ast.AST) -> object:
    """Give the value of a constant, and otherwise something that is true."""
    return node.value if isinstance(node, ast.Constant) else True


class Lines(ast.NodeVisitor):
    """Finds the lines of each statement, without those of the statements in it."""

    def __init__(self, tree: ast.Module, written: set[int]) -> None:
        """Read a whole file, of which these lines hold more than a comment."""
        self.written = written
        self.statements: list[tuple[int, int, list[int]]] = []
        self.of_types = type_only(tree)
        self.block(tree.body)

    def block(self, body: list[ast.stmt]) -> None:
        """Read statements that follow each other."""
        for one in body:
            self.statement(one)

    def add(self, first: int, last: int, inner: set[int]) -> None:
        """Note a statement, but for the lines of another one within it."""
        own = [
            at
            for at in range(first, last + 1)
            if at in self.written and at not in inner
        ]
        self.statements.append((first, last, own))

    def statement(self, node: ast.stmt) -> None:
        """Note one statement and those in it."""
        # Python runs nothing for a text that stands alone, nor for what only says of a name
        # whose it is or which type it has.
        is_silent = isinstance(node, (ast.Global, ast.Nonlocal)) or (
            isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant)
        )
        if is_silent or isinstance(node, ast.AnnAssign) and node.value is None:
            return
        bodies = [getattr(node, name, []) for name in ("body", "orelse", "finalbody")]
        parts = [*getattr(node, "handlers", []), *getattr(node, "cases", [])]
        first = start(node)
        inner = [one for body in bodies for one in body] + parts
        last = min((start(one) for one in inner), default=0) - 1
        if inner:
            self.add(first, max(first, last), set())
        else:
            self.simple(node, first)
        if isinstance(node, ast.If) and self.of_types(node.test):
            bodies = bodies[1:]
        for part in parts:
            begins = getattr(part, "pattern", part).lineno
            self.add(begins, max(begins, start(part.body[0]) - 1), set())
            self.block(part.body)
        for body in bodies:
            self.block(body)

    def simple(self, node: ast.stmt, first: int) -> None:
        """Note a statement that holds no other, apart from the functions without a name in it."""
        inner: set[int] = set()
        for one in ast.walk(node):
            if isinstance(one, ast.Lambda) and one.body.lineno > one.lineno:
                begins, ends = one.body.lineno, one.body.end_lineno or one.body.lineno
                own = set(range(begins, ends + 1)) - inner
                if own:
                    self.add(begins, ends, inner)
                    inner |= own
        self.add(first, node.end_lineno or first, inner)


def start(node: Any) -> int:
    """Give the first line, which is that of the first decorator where there is one."""
    if hasattr(node, "pattern"):
        return int(node.pattern.lineno)
    return min(
        [int(node.lineno), *(one.lineno for one in getattr(node, "decorator_list", []))]
    )


def type_only(tree: ast.Module) -> Any:
    """Give what tells whether a condition is `TYPE_CHECKING`, which no run ever meets."""
    names, modules, bound = set(), set(), set()
    for node in ast.walk(tree):
        if isinstance(node, ast.ImportFrom) and node.module == "typing":
            names |= {
                one.asname or one.name
                for one in node.names
                if one.name == "TYPE_CHECKING"
            }
        elif isinstance(node, ast.Import):
            modules |= {
                one.asname or one.name for one in node.names if one.name == "typing"
            }
        elif isinstance(node, (ast.Name, ast.Attribute)) and not isinstance(
            node.ctx, ast.Load
        ):
            bound.add(node.id if isinstance(node, ast.Name) else node.attr)
    names -= bound

    def is_it(test: ast.AST) -> bool:
        if isinstance(test, ast.Attribute):
            of = getattr(test.value, "id", "")
            return (
                test.attr == "TYPE_CHECKING"
                and of in modules - bound
                and test.attr not in bound
            )
        return isinstance(test, ast.Name) and test.id in names

    return is_it


def answer(source: bytes) -> dict[str, Any]:
    """Say all that a file holds."""
    text = read(source)
    tree = ast.parse(text)
    comments: dict[int, tuple[int, str]] = {}
    written: set[int] = set()
    skipped = (
        tokenize.NL,
        tokenize.NEWLINE,
        tokenize.INDENT,
        tokenize.DEDENT,
        tokenize.ENDMARKER,
    )
    lines = text.split("\n")
    for token in tokenize.generate_tokens(io.StringIO(text).readline):
        if token.type == tokenize.COMMENT:
            comments[token.start[0]] = (token.start[1], token.string)
        elif token.type not in skipped:
            written.update(range(token.start[0], token.end[0] + 1))
    written = {at for at in written if lines[at - 1].strip()}
    reader = Reader(text)
    reader.visit(tree)
    for one in reader.functions:
        one["mentions"] = sorted(one["mentions"])
    marked = silenced(text, comments) + reader.unchecked
    return {
        "skips": reader.skips,
        "retries": reader.retries,
        "silenced": sorted(marked, key=lambda one: int(one["at"])),
        "functions": reader.functions,
        "statements": Lines(tree, written).statements,
    }


def main() -> None:
    """Answer for each file."""
    for name in sys.stdin.buffer.read().split(b"\0")[:-1]:
        said: dict[str, Any]
        try:
            with open(name, "rb") as file:
                said = {"read": answer(file.read())}
        except (OSError, SyntaxError, ValueError, LookupError, RecursionError) as why:
            said = {"error": f"{type(why).__name__}: {why}"}
        print(json.dumps(said), flush=True)


main()
