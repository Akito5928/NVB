# Getting started

1. Get the `nvb` binary from the CI artifacts of your GitHub Actions run (or `cargo build --release`).
2. `nvb new HelloWorld && cd HelloWorld && nvb run`
3. Edit `src/Main.nvb`. Entry point: a parameterless `Sub Main()` (in a Module or at top level).
   Top-level statements are also allowed and run first.
4. Add tests under `tests/` using `Imports NVB.Testing` and `Assert.Equal(...)`; run `nvb test`.

Project layout: `nvb.toml`, `src/Main.nvb`, `tests/`, `assets/`, `target/`.
Only a single entry file is compiled for now (multi-file projects are not implemented).
