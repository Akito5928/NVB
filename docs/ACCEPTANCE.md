# v1.0 acceptance status (PROVISIONAL)

The text of the acceptance criteria in *NVB Master Specification 1.0* is not part of this repository and
was not available when this file was written. The table lists feature areas, **not the official
criteria**, and must be checked against the specification before anything is declared accepted.

"Tested" means automated tests on Linux. Windows and macOS results come from GitHub Actions.

| Area | State in 0.6 | Note |
|---|---|---|
| Lexer, parser, diagnostics | Tested | |
| Static types, null safety | Tested | |
| Bytecode compiler and VM | Tested | |
| Classes, interfaces, generics, enums, lambdas, collections | Tested | |
| JSON, DateTime, Net, SQLite, Web server, hashing | Tested | HTTPS not tried against a real server |
| Graphics | Tested (minimal) | PNG/BMP only |
| GUI model and events | Tested headless | |
| GUI window | **Unverified** | needs the `gui-build` job and a manual check |
| Async/Await | Partial | cooperative, no suspension; no async class methods |
| Threading | Partial | cooperative, no parallelism |
| CLI `new init run test check fmt clean` | Implemented | |
| `nvb build` | Partial | writes a text listing only |
| Package manager, debugger, language server | Not implemented | |
| Multi-file projects | Not implemented | |
| Structure, overloading, Get/Set properties, Event, user exceptions, ByRef | Not implemented | |

The agreed bar for GUI/Graphics is "a minimal form that works"; polishing is left until before 1.0.
