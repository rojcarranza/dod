# 0012 The Java, Python and Go tools

Status: accepted
Date: 2026-12-29

## Context

The owner's work projects hold Java, Python, Go and Shell.
Python comes first, then Java with Maven or Gradle, then Go. Until Dec 30, 2026 Java came first.
A trial on Linux ran each tool on a small sample with a planted fault or a count, and each of 21 checks worked.

## Decision

| Job | Java | Python | Go |
|---|---|---|---|
| Format | The formatter that the project's Spotless setup names, else google-java-format | Black where the project's own files name it, else `ruff format` | gofmt |
| Lint | PMD | `ruff check` | golangci-lint, and `go vet` |
| Function length | Checkstyle's `MethodLength` | dod's own count from Python's `ast` | golangci-lint's `funlen` |
| Types and build | the compiler, through Maven or Gradle | mypy | the compiler |
| Tests | the JUnit XML of Maven Surefire and of Gradle | pytest's JUnit XML | `go test -json` |
| 256 inputs | a JUnit parameterized test over dod's seeds | `parametrize` over dod's seeds, or Hypothesis | rapid |
| Coverage | JaCoCo, and the line table of each class file | coverage.py | the cover profile |

The trial ran google-java-format 1.28.0, Spotless 2.46.1, PMD 7.17.0, Checkstyle 11.1.0, Surefire 3.5.4, Gradle 9.1.0, JUnit 5.13.4, JaCoCo 0.8.14, ruff 0.17.8, mypy 2.5.0, pytest 9.2.0, Hypothesis 6.179.0, coverage.py 7.18.1, Go 1.27.3, golangci-lint 2.15.0 and rapid 1.3.0.
It did not run Black, and it wrote no fuzz test in Java or Python. dod's samples have run Black 26.12.0 since, and for Java google-java-format 2.0.0, Spotless 3.12.0 for Maven and 8.12.0 for Gradle, PMD 7.31.0, Checkstyle 14.6.0, Maven 3.10.3 and Gradle 9.9.4.

The team's own formatter counts where the project pins it.
For Python the project's own files choose it, and a lock only gives its version: a lock also holds what other packages need.
Where it names one that dod does not run, such as another formatter plugin of the build, or yapf or autopep8 for Python, Format reads as not run.
On SnakeYAML, a public Java project with a formatter of its own, google-java-format would change each of its 664 Java files.

jqwik, the best-known library for Java property tests, is left out.
Its project says it is not meant for AI coding agents, and it is in maintenance mode.

The trial settled how to read each tool:

- Count each test case in a JUnit file, never the file's total. Surefire's total said 1 test where 257 ran. A `flakyFailure` element is a retry.
- JaCoCo leaves out a method that carries an annotation with `Generated` in its name. `javap -l` on the class file still lists its lines.
- Give coverage.py dod's own settings file, which overrules `pragma: no cover`.
- Run pytest with `-p no:rerunfailures`, because a rerun shows only as two cases with one name.
- Go's cover profile leaves out the files for other systems. `go list` names them in `IgnoredGoFiles`.
- 256 files that dod writes to `testdata/fuzz` in its copy ran and were counted, and a planted crash failed.

## Consequences

Each tool can be replaced behind its adapter.
A project adds `mise.toml` and `AGENTS.md`, which is enough to start the report.
Some versions can come only from the project's own files: those of pytest, its plugins, coverage.py and Hypothesis, and of a Maven plugin whose version a parent outside the project gives.
The checks that need one read as not run until those files name it.

## How we will check that it holds

A sample for each rule runs the real tool.
