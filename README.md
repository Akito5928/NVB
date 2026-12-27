<p align="center">
  <img src="assets/brand/nvb-lockup.svg" alt="NVB — Next VisualBasic. Free VB. Beyond Office." width="760">
</p>

<p align="center">
  <strong>Free VB. Beyond Office.</strong><br>
  Visual Basic-inspired readability. A world beyond Office.
</p>

<p align="center">
  <a href="https://github.com/Akito5928/NVB/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Akito5928/NVB/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/Akito5928/NVB/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Akito5928/NVB"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/License-MIT-blue.svg"></a>
</p>

<p align="center">
  <a href="README.ja.md">日本語</a> ·
  <a href="docs/README.md">Documentation</a> ·
  <a href="https://github.com/Akito5928/NVB/releases">Releases</a> ·
  <a href="https://github.com/Akito5928/NVB/issues">Issues</a>
</p>

---

NVB (**Next VisualBasic**) is an independent, general-purpose programming language inspired by Visual Basic. It brings approachable, readable syntax to standalone software development—without requiring Microsoft Office.

NVB is built in Rust and includes a compiler, bytecode virtual machine, standard library, command-line tools, and a separate GUI-enabled runtime.

> **Current release: v1.0.0**
>
> The v1.0 language core, compiler, VM, CLI, standard-library features, graphics, and GUI runtime are available. Some capabilities remain deliberately limited: asynchronous operations and threading are cooperative rather than parallel, multi-file projects are not supported yet, and `nvb build` currently emits a bytecode listing rather than a standalone executable. See [implementation status](docs/STATUS.md) for the precise scope.

## Why NVB?

Visual Basic made programming approachable through readable syntax and a straightforward development experience. NVB takes inspiration from that philosophy and applies it to a standalone, cross-platform language.

- **Readable by design** — familiar, expressive syntax without requiring an Office host.
- **Statically typed** — explicit types, type inference for local variables, and compile-time diagnostics.
- **Null-safe** — nullable types and flow-aware checks help catch unsafe access.
- **Modern language features** — classes, interfaces, generics, enums, lambdas, and collections.
- **Batteries included** — JSON, date/time, networking, SQLite, web-server primitives, hashing, and more.
- **Graphics and GUI** — a graphics API and a separate GUI-enabled executable.
- **Cross-platform toolchain** — CI builds and tests the regular CLI on Windows, Linux, and macOS.

## A taste of NVB

```vb
Module Main
    Sub Main()
        Dim language As String = "NVB"
        Print $"Hello, {language}!"

        Dim numbers As New List<Integer>()
        numbers.Add(10)
        numbers.Add(20)
        numbers.Add(30)

        Dim total As Integer = 0
        For Each number In numbers
            total += number
        Next

        Print $"Total: {total}"
    End Sub
End Module
```

## Get started

### 1. Get the compiler

Download the regular CLI artifact for your operating system from the latest successful [GitHub Actions CI run](https://github.com/Akito5928/NVB/actions/workflows/ci.yml), or build from source with Rust:

```sh
git clone https://github.com/Akito5928/NVB.git
cd NVB
cargo build --release --workspace
```

The executable is written to `target/release/nvb` (Windows: `target/release/nvb.exe`).

### 2. Create and run a project

```sh
nvb new HelloWorld
cd HelloWorld
nvb run
```

Edit `src/Main.nvb` and run the project again. A parameterless `Sub Main()` is the conventional entry point; top-level statements are also supported.

### 3. Explore examples

```sh
nvb run examples/basics.nvb
nvb test
nvb check
nvb fmt
```

For a guided walkthrough, see [Getting Started](docs/getting-started.md).

## What is included in v1.0?

| Area | Available today |
|---|---|
| Language | Static typing, null safety, modules, classes, interfaces, enums, generics, lambdas |
| Runtime | Bytecode compiler and VM, exceptions, collections |
| Standard library | File I/O, JSON, DateTime/TimeSpan, HTTP/TCP/UDP/DNS, SQLite, HTTP server, hashing |
| Graphics | Bitmap operations and drawing primitives |
| GUI | Widget model and a separate GUI-enabled executable |
| Tooling | `new`, `init`, `run`, `build` (listing output), `test`, `check`, `fmt`, `clean` |

### Important limitations

NVB v1.0 is a real first release, not a claim that every planned feature is complete.

- Async/Await and Threading use a **cooperative, single-threaded execution model**. They do not provide parallel execution or task suspension.
- Async methods inside classes are not implemented.
- Multi-file projects are not implemented; a project currently compiles a single entry file.
- `nvb build` writes a bytecode listing to `target/`; it does not yet produce a standalone executable.
- Package management, debugger, language server, and GUI designer are not implemented.
- GUI windows have been manually checked on Windows. Linux and macOS GUI builds are compiled by CI, but their window rendering has not been manually verified.
- HTTPS client support is implemented but has not been verified against a real external server during development.

See [Known limitations and implementation status](docs/STATUS.md) and the [GUI/runtime notes](docs/gui.md).

## Project architecture

NVB is organized as a Rust workspace:

| Component | Responsibility |
|---|---|
| `nvb-syntax` | Lexer, AST, parser, and diagnostics |
| `nvb-semantic` | Name resolution, type checking, and null-safety analysis |
| `nvb-compiler` | Bytecode definitions and code generation |
| `nvb-vm` | Virtual machine and runtime libraries |
| `nvb-formatter` | Source formatting |
| `nvb-cli` | The `nvb` command-line executable |
| `gui/nvb-gui` | Separate GUI-enabled executable and window renderer |

The regular CLI and GUI-enabled executable are intentionally separate. The regular build does not open native windows.

## Documentation

Start with the guide that matches what you want to do:

- [Getting Started](docs/getting-started.md) — install, create, and run your first project.
- [Syntax Reference](docs/syntax.md) — language syntax and supported constructs.
- [Standard Library](docs/standard-library.md) — built-in APIs and namespaces.
- [CLI Reference](docs/cli.md) — commands, arguments, and exit codes.
- [GUI, Graphics, Async, and Threading](docs/gui.md) — runtime behavior and platform notes.
- [Language Design Notes](docs/language-spec.md) — implementation decisions and current language semantics.
- [Implementation Status](docs/STATUS.md) — implemented features, limitations, and future work.
- [v1.0 Acceptance Criteria](docs/ACCEPTANCE.md) — the documented release acceptance baseline.
- [Documentation Index](docs/README.md) — all documentation in one place.

## Roadmap

The v1.0 foundation is in place. Future work is expected to focus on language completeness, larger projects, developer tooling, and runtime capabilities.

Potential areas include:

- Structure types, overloads, custom property accessors, events, and ByRef parameters.
- Multi-file projects and user-defined exceptions.
- A real standalone build artifact and serialized bytecode.
- Package management, debugger, and language-server support.
- True asynchronous suspension and parallel execution.
- Runtime safety, performance, and broader platform verification.

The roadmap is exploratory; planned items are not promises or current features. See [Implementation Status](docs/STATUS.md) for the current list.

## Contributing

Contributions, bug reports, and thoughtful feature discussions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening an issue or pull request. For security-sensitive reports, see [SECURITY.md](SECURITY.md).

## License

NVB is released under the [MIT License](LICENSE).
