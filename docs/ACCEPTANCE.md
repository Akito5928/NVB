# v1.0 acceptance criteria

The original master specification is no longer available. These criteria replace it.

## Required for 1.0

| # | Criterion | State |
|---|---|---|
| 1 | `Await` is accepted only in Async code and top-level code | done, tested |
| 2 | Exceptions of never-awaited tasks are reported on stderr | done, tested |
| 3 | `MessageBox.Show` fails in the regular build, like `Application.Run` | done, tested |
| 4 | In the GUI build a message is shown even if no window was opened | implemented, **check by hand** |
| 5 | Every CI job succeeds, including `gui-build` | **check in Actions** |
| 6 | `gui/check.nvb` works on Windows (all six steps) | **check by hand** |
| 7 | Documentation matches the behaviour; version is 1.0.0 | done |

The build is a release candidate until 4, 5 and 6 are confirmed.
The Linux and macOS windows only need to build; they are documented as unchecked.

## After 1.0
Multi-file projects, Structure, overloading, Get/Set properties, Event, user-defined exceptions, ByRef,
real `nvb build` artifacts, parallel execution, package manager, debugger, language server.
