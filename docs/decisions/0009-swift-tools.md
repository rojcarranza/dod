# 0009 The Swift tools

Status: accepted
Date: 2026-12-26

## Context

Swift needs the same checks as Rust and Shell.
A trial ran the tools on a private Swift app, on macOS with Xcode and on Linux.

## Decision

| Job | Tool | Instead of | Gives up |
|---|---|---|---|
| Format | swift-format, from the toolchain | SwiftFormat | Its larger set of rules |
| Lint | SwiftLint, pinned with mise | swift-format's lint alone, which found nothing in the app | With its default rules it finds much that a project never held itself to, so a project sets its own rules |
| Function length | dod's own count from the compiler's parser | SwiftLint's rule, which passes over computed properties | dod keeps one more count |
| Which lines hold code | `swiftc -frontend -dump-parse`, its text form | tree-sitter-swift, which failed on 56 of the app's files. The JSON form, which came out broken for 3 | A printed form that may change with a Swift release, which then reads as not run |
| Tests | `swift test` and `xcodebuild`, with Swift Testing and XCTest | their JUnit file, which names no cases and shows a skipped XCTest as passed | dod reads two or three kinds of output |
| Coverage | llvm-cov for packages, Xcode's result bundle and llvm-cov for an app | Xcode's report alone, which leaves out the project's own packages | One build setting and one more read |
| Property tests | a Swift Testing test that takes a list of seeds | PropertyBased, which alone takes a new seed each run and reports no case count. Exhaust, which was read and not run, is 104,458 lines by one author | No shrinking: a failure names its seed. A project may still use PropertyBased to make the inputs |
| Pins | `.swift-version` and `.xcode-version` | mise, which does not hold Xcode | Two more files that dod reads |
| Contract tests of a published package | `swift package diagnose-api-breaking-changes` | a written test alone | Nothing |

The trial settled how to read each tool:

- Count an app's test cases from Xcode's result bundle. It names each case of a test with arguments and each skipped test with its reason. A loop inside one test shows no cases.
- Count a package's Swift Testing tests from the file of `--event-stream-output-path`, and its XCTest tests from the console output. That file leaves XCTest out, and the file of `--parallel --xunit-output` shows a skipped test as passed.
- A seed set as `TEST_RUNNER_DOD_SEED` reaches a test in the simulator, and one seed gives the same cases twice.
- Build an app with `CLANG_COVERAGE_MAPPING=YES`, and read each framework in `PackageFrameworks` with `llvm-cov export` against `Coverage.profdata`. Without it, app tests of package code count for nothing.
- Give the parser the target's Swift language mode with `-swift-version`. Without it, a file that uses a newer form, such as a bare regex literal, does not parse.
- Count only lines inside function bodies, as for Rust. A constant's value has no count in any coverage file.
- Leave `.build` folders out of the lint. They hold generated code.

## Consequences

Each tool can be replaced behind the Swift adapter.
A project that needs Xcode is judged on macOS alone, so a Linux computer reads its checks as not run and cannot push it where the push guard holds it.

## How we will check that it holds

A sample for each rule runs the real tool.
