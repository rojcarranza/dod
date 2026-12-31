"""Says what the files whose names come on the input hold of tests, and which lines are code.

A name ends with a zero byte. For each file one line of JSON names its skips, its
silenced checks, its functions and its statements, or why the file cannot be read.
"""

from __future__ import annotations

import ast
import io
import json
import os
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
    (r"[#;]\s*(?:fmt|yapf):\s*(?:off|skip|disable)\b", False),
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
    # Git ends a line at a line feed alone, so the lines that a change edits would not be those
    # that Python runs.
    if re.search(rb"\r(?!\n)", source):
        raise ValueError(
            "a line ends with a lone carriage return, which Git takes for no line end: "
            "end each line with a line feed"
        )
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
        self.defined: set[str] = set()
        self.unbound: list[tuple[str, int, str]] = []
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
        if function["is_test"]:
            self.defined.add(node.name)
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
        self.renamed(node.targets, node.value)
        self.unbind(node, node.targets)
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

    def visit_AnnAssign(self, node: ast.AnnAssign) -> None:
        """Read an assignment that names a type."""
        if node.value is not None:
            self.renamed([node.target], node.value)
        self.generic_visit(node)

    def visit_Delete(self, node: ast.Delete) -> None:
        """Find a test that is taken away after it was written."""
        self.unbind(node, node.targets)
        self.generic_visit(node)

    def renamed(self, targets: Sequence[ast.expr], value: ast.expr) -> None:
        """Know a new name that is given to a part of pytest or unittest."""
        name = self.dotted(value)
        if name.split(".")[0] not in ("pytest", "unittest"):
            return
        for one in targets:
            if isinstance(one, ast.Name):
                self.imported[one.id] = name

    def unbind(self, node: ast.stmt, targets: Sequence[ast.expr]) -> None:
        """Note a name that loses what it stood for, outside each function."""
        if self.around:
            return
        flat = [
            inner
            for one in targets
            for inner in (one.elts if isinstance(one, (ast.Tuple, ast.List)) else [one])
        ]
        for one in flat:
            name = one.id if isinstance(one, ast.Name) else global_name(one)
            if name:
                self.unbound.append((name, node.lineno, self.source(node)))

    def taken_away(self) -> list[Place]:
        """Give each test whose name is deleted or given to something else."""
        return [
            place(what, at, name, "a condition")
            for name, at, what in self.unbound
            if name in self.defined
        ]

    def visit_Name(self, node: ast.Name) -> None:
        """Look at a name that stands alone."""
        # A name that is given a value here does not stand for what it did.
        if not isinstance(node.ctx, ast.Store):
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
        name = canonical(self.dotted(node))
        last = name.rpartition(".")[2]
        for function in self.around:
            function["mentions"].add(last)
        whole = call or node
        at = getattr(whole, "lineno", 1)
        if last == "skipTest" and call:
            name = "unittest.SkipTest"
        if call and last in ("add_marker", "applymarker") and call.args:
            given = node_value(call.args[0])
            if given in ("flaky", "skip", "skipif", "xfail"):
                name, call = f"pytest.mark.{given}", None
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


def global_name(target: ast.expr) -> str:
    """Give the name that `globals()["name"]` or `one.__globals__["name"]` stands for."""
    if not isinstance(target, ast.Subscript):
        return ""
    held = target.value
    if isinstance(held, ast.Call):
        is_globals = isinstance(held.func, ast.Name) and held.func.id == "globals"
    else:
        is_globals = isinstance(held, ast.Attribute) and held.attr == "__globals__"
    name = node_value(target.slice)
    return name if is_globals and isinstance(name, str) else ""


def canonical(name: str) -> str:
    """Give the name that the lists above have for a part of pytest or unittest."""
    raised = {
        "_pytest.outcomes.Skipped": "pytest.skip",
        "_pytest.outcomes.XFailed": "pytest.xfail",
    }
    name = raised.get(name, name)
    for long, short in (
        ("unittest.case.", "unittest."),
        ("_pytest.outcomes.", "pytest."),
    ):
        if name.startswith(long):
            name = short + name[len(long) :]
    # `pytest.skip.Exception` is what `pytest.skip` raises.
    return name.removesuffix(".Exception")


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
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            typed = isinstance(node, ast.ImportFrom) and node.module == "typing"
            # Any other import that takes the name binds it to something else.
            bound |= {
                "TYPE_CHECKING"
                for one in node.names
                if (one.asname or one.name) == "TYPE_CHECKING"
                and not (typed and one.name == "TYPE_CHECKING")
            }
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
        elif isinstance(node, ast.arg):
            bound.add(node.arg)
        elif isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            bound.add(node.name)
        elif isinstance(node, ast.ImportFrom):
            bound |= {one.asname or one.name for one in node.names}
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


def mypy_takes(test: ast.expr) -> bool | None:
    """Give what mypy takes a condition for, which it does by these names alone."""
    if isinstance(test, ast.UnaryOp) and isinstance(test.op, ast.Not):
        taken = mypy_takes(test.operand)
        return None if taken is None else not taken
    if isinstance(test, ast.BoolOp):
        decides = isinstance(test.op, ast.Or)
        parts = [mypy_takes(one) for one in test.values]
        if decides in parts:
            return decides
        return None if None in parts else not decides
    name = getattr(test, "id", getattr(test, "attr", ""))
    return True if name in ("TYPE_CHECKING", "MYPY") else None


def only_binds(node: ast.AST) -> bool:
    """Tell whether a statement or expression does no more than a stand-in for a type does."""
    if isinstance(node, (ast.Constant, ast.Name, ast.Attribute)):
        return True
    if isinstance(node, (ast.Import, ast.ImportFrom, ast.Pass)):
        return True
    if isinstance(node, ast.Assign):
        return isinstance(node.value, (ast.Constant, ast.Name, ast.Attribute))
    return isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant)


def hidden_by(node: ast.AST, after: dict[int, list[ast.stmt]]) -> list[Any]:
    """Give what of a statement or expression runs and is passed over by mypy."""
    if isinstance(node, (ast.If, ast.IfExp, ast.While, ast.Assert)):
        taken = mypy_takes(node.test)
    elif isinstance(node, ast.match_case) and node.guard is not None:
        taken = mypy_takes(node.guard)
    elif isinstance(node, ast.BoolOp):
        decides = isinstance(node.op, ast.Or)
        parts = [mypy_takes(one) for one in node.values]
        return node.values[parts.index(decides) + 1 :] if decides in parts else []
    else:
        return []
    if taken is None:
        return []
    if isinstance(node, ast.Assert):
        # mypy reads nothing that stands after an assert which it takes to fail.
        return [] if taken else after.get(id(node), [])
    if isinstance(node, ast.match_case):
        return [] if taken else node.body
    if isinstance(node, ast.While):
        return node.orelse if taken else node.body
    hidden = node.orelse if taken else node.body
    return hidden if isinstance(hidden, list) else [hidden]


def unseen(tree: ast.Module) -> list[Place]:
    """Give each part that runs and that mypy never reads."""
    after: dict[int, list[ast.stmt]] = {}
    for node in ast.walk(tree):
        for _, value in ast.iter_fields(node):
            if isinstance(value, list):
                for at, one in enumerate(value):
                    if isinstance(one, ast.Assert):
                        after[id(one)] = value[at + 1 :]
    found: list[Place] = []
    for node in ast.walk(tree):
        hidden = hidden_by(node, after)
        if not all(map(only_binds, hidden)):
            what = "code beside TYPE_CHECKING that mypy never reads"
            found.append(place(what, start(hidden[0]), WHOLE))
    return found


def stub_beside(name: bytes) -> list[Place]:
    """Count a stub beside its code that leaves a type open: mypy shows each file that imports it
    the stub alone, so such a stub ends the check of them all."""
    if not name.endswith(b".pyi") or not os.path.isfile(name[: -len(b".pyi")] + b".py"):
        return []
    with open(name, "rb") as file:
        tree = ast.parse(read(file.read()))
    for node in ast.walk(tree):
        if isinstance(node, (ast.expr, ast.stmt)) and leaves_open(node):
            what = "a stub that stands for the code beside it"
            return [place(what, node.lineno, WHOLE)]
    return []


def leaves_open(node: ast.AST) -> bool:
    """Tell whether a part of a stub stands for any type at all."""
    if isinstance(node, (ast.Name, ast.Attribute)):
        return getattr(node, "id", getattr(node, "attr", "")) in ("Any", "Incomplete")
    if not isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
        return False
    spec = node.args
    given = [*spec.posonlyargs, *spec.args]
    if given and given[0].arg in ("self", "cls"):
        given = given[1:]
    rest = [*spec.kwonlyargs, spec.vararg, spec.kwarg]
    every = [*given, *(one for one in rest if one is not None)]
    untyped = any(one.annotation is None for one in every)
    return node.name == "__getattr__" or node.returns is None or untyped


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
    marked = silenced(text, comments) + reader.unchecked + unseen(tree)
    return {
        "skips": reader.skips + reader.taken_away(),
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
            said["read"]["silenced"] += stub_beside(name)
        except (OSError, SyntaxError, ValueError, LookupError, RecursionError) as why:
            said = {"error": f"{type(why).__name__}: {why}"}
        print(json.dumps(said), flush=True)


main()
