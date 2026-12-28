# NVB Project Context

> This file is the project handoff document for contributors, maintainers, and AI coding assistants.
> Read it before making substantial changes.

## Identity

- **Project:** Next VisualBasic (NVB)
- **Tagline:** Free VB. Beyond Office.
- **Positioning:** An independent, general-purpose programming language inspired by Visual Basic. NVB is not a Microsoft Visual Basic successor and does not require Microsoft Office.
- **Repository:** https://github.com/Akito5928/NVB
- **Current release baseline:** 1.0.0
- **Implementation language:** Rust (Cargo workspace), with a separate GUI crate.

## Product goals

NVB aims to combine approachable, readable syntax with a standalone development experience. The project includes a compiler, bytecode virtual machine, standard library, CLI, and a separate GUI-enabled executable.

The long-term direction is a practical, cross-platform general-purpose language. Do not describe planned capabilities as already implemented.

## Repository map

| Path | Purpose |
|---|---|
| `crates/nvb-syntax` | Lexer, AST, parser, diagnostics |
| `crates/nvb-semantic` | Name resolution, type checking, null-safety analysis |
| `crates/nvb-compiler` | Bytecode definitions and code generation |
| `crates/nvb-vm` | Virtual machine and runtime / standard library |
| `crates/nvb-formatter` | Source formatter |
| `crates/nvb-cli` | `nvb` command-line executable |
| `gui/nvb-gui` | Separate GUI-enabled executable and renderer |
| `docs/` | User documentation, implementation status, and design notes |
| `examples/` | Example NVB programs |
| `assets/brand/` | Official brand SVG assets |

The root Cargo workspace intentionally excludes `gui`; build the GUI crate separately.

## Current implementation baseline

NVB 1.0 includes a statically typed language, compiler and stack-based bytecode VM, CLI, standard-library APIs (including file I/O, JSON, date/time, networking, SQLite, HTTP server primitives, hashing and graphics), and a GUI widget model.

Important qualifications:

- Async/Await and Threading are cooperative and single-threaded. They do not provide true parallel execution or task suspension.
- Async methods inside classes are not implemented.
- Multi-file project compilation is not implemented.
- `nvb build` currently writes a bytecode listing, not a standalone executable.
- Package management, debugger, language server, and GUI designer are not implemented.
- GUI window rendering has been manually checked on Windows; Linux and macOS are build-checked, not manually rendering-verified.
- HTTPS client support has not been verified against a real external server during development.

See [docs/STATUS.md](docs/STATUS.md) for the maintained feature inventory and limitations.

## Source-of-truth order

When information differs, use this order:

1. Current source code and automated tests for actual shipped behavior.
2. Versioned documentation in this repository, especially [docs/STATUS.md](docs/STATUS.md), [docs/language-spec.md](docs/language-spec.md), and [docs/ACCEPTANCE.md](docs/ACCEPTANCE.md).
3. README files for the public project overview.
4. This handoff file for orientation only.

The original NVB Master Specification used early in development is not present in this repository. Do not claim it is available or infer its missing contents. The current implementation and tests define actual behavior.

## Engineering rules

- Preserve the distinction between implemented, partially implemented, planned, and unverified behavior.
- For language/runtime changes, update tests and the relevant documentation in the same change.
- Avoid silently changing language semantics; document compatibility implications.
- Keep the regular CLI and GUI-enabled executable separate unless a deliberate architecture change is approved.
- Keep `Cargo.lock` committed.
- Do not claim a platform was manually tested when CI only compiled it.
- Review existing code and tests before implementing a feature; do not rely on this summary as a substitute for source inspection.

## Where to continue

Start with:

1. [docs/ROADMAP.md](docs/ROADMAP.md) — prioritized next work.
2. [docs/KNOWN_ISSUES.md](docs/KNOWN_ISSUES.md) — known limitations and verification gaps.
3. [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) — build and test commands.
4. [docs/README.md](docs/README.md) — documentation index.

For user-facing setup, see [docs/getting-started.md](docs/getting-started.md).
For contribution conventions, see [CONTRIBUTING.md](CONTRIBUTING.md).
