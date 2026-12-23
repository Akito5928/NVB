# Next VisualBasic (NVB)

**Free VB. Beyond Office.**

NVB keeps the readable syntax of Visual Basic and removes the dependency on Office: a standalone,
statically typed, null-safe language with a compiler, a bytecode VM and a CLI, written in Rust.

> **Status: 0.6 (milestone 6).** Language core, classes, generics, lambdas, VM, CLI and a standard library
> including Graphics and a GUI widget model work and are tested. Async/Await and Threading are
> **cooperative** (nothing runs in parallel), the window renderer is **unverified**, and multi-file
> projects, the package manager and more are not implemented.
> See [docs/STATUS.md](docs/STATUS.md). This is not a 1.0 release.

```vb
Module Main
    Sub Main()
        Dim name As String = "NVB"
        Print $"Hello, {name}!"
    End Sub
End Module
```

## Build (GitHub Actions)

Pushing to GitHub runs `.github/workflows/ci.yml`, which builds and tests on Windows, Linux and macOS
and uploads the `nvb` binary as an artifact. Locally (optional): `cargo build --release`.

## Use

```text
nvb new HelloWorld     # create a project
cd HelloWorld
nvb run                # run src/Main.nvb
nvb test               # run tests/*.nvb
nvb check              # type-check only
nvb fmt                # format sources
nvb build              # compile; writes a bytecode listing to target/
nvb run examples/basics.nvb   # run a single file
```

## Layout

| Crate | Role |
|---|---|
| `nvb-syntax` | lexer, AST, parser (with error recovery), diagnostics |
| `nvb-semantic` | name resolution, type checking, null safety |
| `nvb-compiler` | bytecode definition and code generator |
| `nvb-vm` | virtual machine and runtime library |
| `nvb-formatter` | `nvb fmt` |
| `nvb-cli` | the `nvb` binary |
| `gui/nvb-gui` | GUI-enabled `nvb` (separate from the workspace) |

Docs: [Getting started](docs/getting-started.md) · [Syntax](docs/syntax.md) ·
[Standard library](docs/standard-library.md) · [CLI](docs/cli.md) · [Language notes](docs/language-spec.md) ·
[GUI, Graphics, Async](docs/gui.md) · [Acceptance](docs/ACCEPTANCE.md) ·
[Implementation status](docs/STATUS.md)

License: MIT
