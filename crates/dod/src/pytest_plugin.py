"""Has pytest say which tests it ran and on how many inputs, and leave none out.

dod loads this file into pytest as a plug-in of its own.
"""

from __future__ import annotations

import importlib
import importlib.util
import json
import os
import sys
from typing import Any

pytest = importlib.import_module("pytest")

NOTES = os.environ.pop("DOD_NOTES")
SEED = int(os.environ["DOD_SEED"])
CASES = int(os.environ["DOD_CASES"])

noted: dict[str, list[Any]] = {"found": [], "unread": [], "failed": [], "restored": []}
inputs = pytest.StashKey()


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


@pytest.hookimpl(hookwrapper=True, tryfirst=True)
def pytest_collection_modifyitems(items: list[Any], config: Any) -> Any:
    """Put back each test that the project takes out, and count what each is given."""
    chosen = list(items)
    yield
    marks = importlib.import_module("_pytest.mark")
    marks.deselect_by_keyword(chosen, config)
    marks.deselect_by_mark(chosen, config)
    kept = set(items)
    gone = [one for one in chosen if one not in kept]
    items.extend(gone)
    noted["restored"].extend(one.nodeid for one in gone)
    noted["found"].extend(one.nodeid for one in items)
    count(items)


def count(items: list[Any]) -> None:
    """Tell each case of a parametrized test how many of dod's seeds the test is given."""
    ours = range(SEED, SEED + CASES)
    tests: dict[str, dict[str, set[int]]] = {}
    for item in items:
        given = tests.setdefault(whole(item), {})
        params = getattr(getattr(item, "callspec", None), "params", {})
        for name, value in params.items():
            if type(value) is int and value in ours:
                given.setdefault(name, set()).add(value)
    for item in items:
        seeds = tests[whole(item)].values()
        item.stash[inputs] = max(map(len, seeds), default=0)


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
    # Each has its own inputs, where the cases of a parametrized test are its inputs together.
    test, tried = (
        (item.nodeid, sum(made)) if made else (whole(item), item.stash[inputs])
    )
    item.user_properties.extend([("dod-test", test), ("dod-inputs", tried)])


@pytest.hookimpl(tryfirst=True)
def pytest_runtest_setup(item: Any) -> None:
    """Name the test in the report, whether or not its setup passes."""
    item.user_properties.append(("dod-name", item.nodeid))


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
