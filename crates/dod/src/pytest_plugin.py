"""Has pytest say which tests it ran and on how many inputs, and leave none out.

dod loads this file into pytest as a plug-in of its own.
"""

from __future__ import annotations

import ast
import importlib
import importlib.util
import inspect
import json
import os
import sys
import unittest
from typing import Any

pytest = importlib.import_module("pytest")

NOTES = os.environ.pop("DOD_NOTES")
SEED = int(os.environ["DOD_SEED"])
CASES = int(os.environ["DOD_CASES"])

noted: dict[str, list[Any]] = {
    "found": [],
    "unread": [],
    "passed_over": [],
    "failed": [],
    "restored": [],
}
ours = range(SEED, SEED + CASES)
collected: list[Any] = []
modules: list[Any] = []


def pytest_configure(config: Any) -> None:
    """Know the mark of the plug-in for retries, which dod leaves out."""
    config.addinivalue_line("markers", "flaky: dod runs no test a second time")
    # Its settings have to stand before a test that names some of its own takes in the others.
    if importlib.util.find_spec("hypothesis") is not None:
        importlib.import_module("hypothesis")


def pytest_pycollect_makemodule() -> None:
    """Have each Hypothesis test take dod's number of inputs, and the same ones each time.

    This comes behind the project's own profile, which a `conftest.py` loads, and before the
    tests of a file take their settings in.
    """
    hypothesis = sys.modules.get("hypothesis")
    if hypothesis is None:
        return
    settings, own = hypothesis.settings, hypothesis.settings()
    too_slow = hypothesis.HealthCheck.too_slow
    settings.register_profile(
        "dod",
        settings(
            own,
            max_examples=max(CASES, own.max_examples),
            derandomize=True,
            database=None,
            deadline=None,
            suppress_health_check={*own.suppress_health_check, too_slow},
        ),
    )
    settings.load_profile("dod")


@pytest.hookimpl(hookwrapper=True, tryfirst=True)
def pytest_ignore_collect(collection_path: Any, config: Any) -> Any:
    """Read the files that a `conftest.py` has pytest pass over."""
    outcome = yield
    if not outcome.get_result():
        return
    # The project's hooks and `collect_ignore` may say it. What pytest itself passes over is no
    # code of the project, such as an environment or a cache.
    is_own = collection_path.is_dir() and (
        collection_path.name == "__pycache__"
        or (collection_path / "pyvenv.cfg").is_file()
        or any(collection_path.match(one) for one in config.getini("norecursedirs"))
    )
    if not is_own:
        noted["restored"].append(name_of(collection_path, config))
        outcome.force_result(False)


def name_of(path: Any, config: Any) -> str:
    """Name a file from the root of the project."""
    return os.path.relpath(path, config.rootpath)


def pytest_itemcollected(item: Any) -> None:
    """Know each test before a hook of the project can take it out.

    A wrapper of a `conftest.py` round the hook below comes before dod's where it is marked
    `tryfirst` too.
    """
    collected.append(item)


@pytest.hookimpl(hookwrapper=True, tryfirst=True)
def pytest_collection_modifyitems(items: list[Any], config: Any) -> Any:
    """Put back each test that the project takes out."""
    yield
    chosen = list(collected)
    marks = importlib.import_module("_pytest.mark")
    marks.deselect_by_keyword(chosen, config)
    marks.deselect_by_mark(chosen, config)
    for one in chosen:
        unawaited(one)
    # A command that names one test has pytest collect no other.
    if not any("::" in one for one in config.args):
        uncollected()
    kept = set(items)
    gone = [one for one in chosen if one not in kept]
    items.extend(gone)
    noted["restored"].extend(one.nodeid for one in gone)
    noted["found"].extend(one.nodeid for one in items)


def unawaited(item: Any) -> None:
    """Note an `async def` test of `unittest`, which passes without running its body.

    A class that runs its tests in another way, as those of Django and Twisted do, awaits them.
    """
    cls = getattr(item, "cls", None)
    if cls is None or not issubclass(cls, unittest.TestCase):
        return
    own = ("run", "__call__", "_callTestMethod")
    base = unittest.TestCase
    if any(getattr(cls, one, None) is not getattr(base, one, None) for one in own):
        return
    if inspect.iscoroutinefunction(getattr(item, "obj", None)):
        why = "an `async def` test of a plain `TestCase` never runs its body"
        noted["passed_over"].append([item.nodeid, why])


def is_function(cls: Any, name: str) -> bool:
    """Tell whether a class holds a function under a name, and no field or other value."""
    one = getattr(cls, name, None)
    return inspect.isfunction(one) or inspect.ismethod(one)


def has_constructor(cls: Any) -> bool:
    """Tell whether pytest passes over a class for its constructor."""
    if issubclass(cls, unittest.TestCase):
        return False
    return cls.__init__ is not object.__init__ or cls.__new__ is not object.__new__


@pytest.hookimpl(hookwrapper=True)
def pytest_pycollect_makeitem(collector: Any, name: str, obj: Any) -> Any:
    """Note a test class that pytest passes over with a warning alone."""
    outcome = yield
    made = outcome.get_result()
    if not isinstance(made, pytest.Class) or not inspect.isclass(obj):
        return
    if not getattr(obj, "__test__", True) or not has_constructor(obj):
        return
    if any(one.startswith("test") and is_function(obj, one) for one in dir(obj)):
        why = "pytest collects no test of a class that has a constructor"
        noted["passed_over"].append([made.nodeid, why])


@pytest.hookimpl(hookwrapper=True)
def pytest_make_collect_report(collector: Any) -> Any:
    """Keep each file of tests that was read, to hold what it says against what was found."""
    outcome = yield
    # A file of doctests is a module too, of pytest or of a plug-in that builds on it, which is not
    # searched for test functions. Such a file may be no Python at all.
    doctest = importlib.import_module("_pytest.doctest")
    is_module = (
        isinstance(collector, pytest.Module)
        and not isinstance(collector, doctest.DoctestModule)
        and collector.path.suffix == ".py"
    )
    if is_module and outcome.get_result().passed:
        modules.append(collector)


def written(body: list[Any], path: str, holder: Any, decorated: bool = False) -> Any:
    """Give each test that the source of a file or a class writes out, with the class or the module
    that holds it now and whether a decorator stands on it or on its class."""
    for node in body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if node.name.startswith("test"):
                is_decorated = decorated or bool(node.decorator_list)
                yield f"{path}::{node.name}", node, holder, is_decorated
        elif isinstance(node, ast.ClassDef):
            cls = getattr(holder, node.name, None)
            is_case = inspect.isclass(cls) and issubclass(cls, unittest.TestCase)
            # A class that was deleted or replaced is known by what it was written to build on.
            is_case |= any(ast.unparse(one).endswith("TestCase") for one in node.bases)
            if not is_case and not node.name.startswith("Test"):
                continue
            # A class that says it holds no tests answers to the rules on skips.
            if inspect.isclass(cls) and (
                not getattr(cls, "__test__", True) or has_constructor(cls)
            ):
                continue
            within = decorated or bool(node.decorator_list)
            yield from written(node.body, f"{path}::{node.name}", cls, within)


def uncollected() -> None:
    """Note each test written in a file that is not among those pytest found there: one that was
    deleted or given to something else, made a fixture or put in a class that is never made.
    """
    names = {whole(one) for one in collected}
    places: set[tuple[str, int]] = set()
    fixtures: set[str] = set()
    for item in collected:
        fixtures.update(getattr(item, "fixturenames", ()))
        function = getattr(item, "obj", None)
        if function:
            # `parameterized` puts a function of its own in a test's place, which names the test
            # as `place_as`. What `mock.patch` wraps round that one stands between.
            function = inspect.unwrap(function)
            function = inspect.unwrap(getattr(function, "place_as", function))
        code = getattr(function, "__code__", None)
        if code is not None:
            places.add((os.path.realpath(code.co_filename), code.co_firstlineno))
    for module in modules:
        # pytest collects nothing from a file that says it holds no tests.
        if not getattr(module.obj, "__test__", True):
            continue
        tree = ast.parse(module.path.read_bytes())
        file = os.path.realpath(module.path)
        found = written(tree.body, module.nodeid, module.obj)
        for test, node, holder, decorated in found:
            first = min([node.lineno, *(one.lineno for one in node.decorator_list)])
            # A test of a class that others build on runs as a test of each of them.
            if (file, first) in places:
                continue
            # A decorator may put other code in a test's place, so the name has to do there.
            # Without one, the code under the name has to be the code that is written.
            if decorated and (test in names or node.name in fixtures):
                continue
            if not getattr(getattr(holder, node.name, None), "__test__", True):
                continue
            noted["passed_over"].append([test, "pytest did not collect this test"])


def seeds(item: Any) -> str:
    """Name each parameter that gives a case one of dod's seeds, with the seed."""
    params = getattr(getattr(item, "callspec", None), "params", {}).items()
    given = [one for one in params if type(one[1]) is int and one[1] in ours]
    return " ".join(f"{name}={value}" for name, value in given)


def whole(item: Any) -> str:
    """Name a test without the case that it is given."""
    own = getattr(item, "originalname", None) or item.name
    return f"{item.parent.nodeid}::{own}"


@pytest.hookimpl(hookwrapper=True, trylast=True)
def pytest_runtest_call(item: Any) -> Any:
    """Count the inputs that Hypothesis made and that the test ran on."""
    statistics = sys.modules.get("hypothesis.statistics")
    made: list[int] = []
    if statistics is None:
        yield
    else:
        before = statistics.collector.value

        def note(phases: dict[str, Any]) -> None:
            cases = phases.get("generate-phase", {}).get("test-cases", [])
            made.append(sum(one["status"] == "valid" for one in cases))
            if before is not None:
                before(phases)

        with statistics.collector.with_value(note):
            yield
    # A test may record a property under dod's names, and the first of a name is the one read: so
    # dod writes each of its own here, before any that a fixture records as it ends.
    item.user_properties[:] = [
        one
        for one in item.user_properties
        if one[0] == "dod-name" or not str(one[0]).startswith("dod-")
    ]
    # Each has its own inputs, where the cases of a parametrized test are its inputs together. dod
    # counts those, since only the whole report says which cases ran.
    counted = ("dod-inputs", sum(made))
    seeded = ("dod-seeds", "" if made else seeds(item))
    name = ("dod-test", item.nodeid if made else whole(item))
    # What the test ran on stands right after its name.
    item.user_properties.extend(
        [name, counted, seeded] if made else [name, seeded, counted]
    )


@pytest.hookimpl(hookwrapper=True, tryfirst=True)
def pytest_runtest_setup(item: Any) -> Any:
    """Name the test in the report, whether or not its setup passes."""
    item.user_properties.append(("dod-name", item.nodeid))
    yield


def pytest_runtest_logreport(report: Any) -> None:
    """Note each failure, since one that ran again may stand in the report as passed."""
    if report.outcome not in ("passed", "skipped"):
        noted["failed"].append(report.nodeid)


def pytest_collectreport(report: Any) -> None:
    """Note each file that could not be read."""
    if report.failed:
        noted["unread"].append([report.nodeid, str(report.longrepr)])


def pytest_unconfigure() -> None:
    """Leave the notes for dod."""
    with open(NOTES, "w", encoding="utf-8") as file:
        json.dump(noted, file)
