"""Has pytest say which tests it ran and on how many inputs, and leave none out.

dod loads this file into pytest as a plug-in of its own.
"""

from __future__ import annotations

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

noted: dict[str, list[Any]] = {"found": [], "unread": [], "failed": [], "restored": []}
ours = range(SEED, SEED + CASES)
collected: list[Any] = []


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
        unread_coroutine(one)
    kept = set(items)
    gone = [one for one in chosen if one not in kept]
    items.extend(gone)
    noted["restored"].extend(one.nodeid for one in gone)
    noted["found"].extend(one.nodeid for one in items)


def unread_coroutine(item: Any) -> None:
    """Note an `async def` test of `unittest`, which passes without running its body."""
    cls = getattr(item, "cls", None)
    if cls is None or not issubclass(cls, unittest.TestCase):
        return
    if issubclass(cls, unittest.IsolatedAsyncioTestCase):
        return
    if inspect.iscoroutinefunction(getattr(item, "obj", None)):
        why = "an `async def` test of a plain `TestCase` never runs its body"
        noted["unread"].append([item.nodeid, why])


@pytest.hookimpl(hookwrapper=True)
def pytest_pycollect_makeitem(collector: Any, name: str, obj: Any) -> Any:
    """Note a test class that pytest passes over with a warning alone."""
    outcome = yield
    made = outcome.get_result()
    if not isinstance(made, pytest.Class) or not inspect.isclass(obj):
        return
    if issubclass(obj, unittest.TestCase) or not getattr(obj, "__test__", True):
        return
    own = obj.__init__ is not object.__init__ or obj.__new__ is not object.__new__
    if own and any(one.startswith("test") for one in dir(obj)):
        why = "pytest collects no test of a class that has a constructor"
        noted["unread"].append([made.nodeid, why])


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
    # A test may record a property under dod's names, and the first of a name is the one read.
    item.user_properties[:] = [
        one
        for one in item.user_properties
        if one[0] == "dod-name" or not str(one[0]).startswith("dod-")
    ]
    # Each has its own inputs, where the cases of a parametrized test are its inputs together. dod
    # counts those, since only the whole report says which cases ran.
    item.user_properties.extend(
        [("dod-test", item.nodeid), ("dod-inputs", sum(made))]
        if made
        else [("dod-test", whole(item)), ("dod-seeds", seeds(item))]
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
