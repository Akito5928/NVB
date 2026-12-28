# Development Guide

This guide describes the repository's documented Rust/Cargo workflow. Check the CI workflow and crate manifests if commands or dependencies change.

## Requirements

- Git
- A stable Rust toolchain with Cargo
- Platform development libraries required by the GUI backend when building the GUI crate

NVB's regular CLI workspace and GUI-enabled executable are built separately.

## Clone

```sh
git clone https://github.com/Akito5928/NVB.git
cd NVB
```

## Format, test, and build the regular CLI

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo build --release --workspace
```

Run a CLI smoke test after building:

```sh
./target/release/nvb version
./target/release/nvb run examples/hello.nvb
```

On Windows, use `target/release/nvb.exe` instead of `target/release/nvb`.

## Build the GUI-enabled executable

The GUI crate is excluded from the root workspace and has its own manifest:

```sh
cargo build --release --manifest-path gui/nvb-gui/Cargo.toml
```

On Linux, the current CI workflow installs these system development packages before building:

```sh
sudo apt-get update
sudo apt-get install -y libxkbcommon-dev libgl1-mesa-dev libx11-dev libwayland-dev libxcb1-dev
```

Other operating systems may require the native dependencies expected by the GUI backend. Consult the upstream GUI framework documentation and the CI workflow rather than assuming the Linux package list applies elsewhere.

## Run NVB programs

If the CLI is available on your PATH:

```sh
nvb new HelloWorld
cd HelloWorld
nvb run
```

The generated project uses `src/Main.nvb`. A parameterless `Sub Main()` is the conventional entry point; top-level statements are also supported.

Useful project commands include:

```sh
nvb test
nvb check
nvb fmt
nvb clean
```

See [Getting Started](getting-started.md) and the [CLI Reference](cli.md) for details.

## CI workflow

The workflow is defined in [`.github/workflows/ci.yml`](../.github/workflows/ci.yml).

It currently has two job groups:

1. **Regular workspace:** release build, workspace tests, and CLI smoke test on Windows, Ubuntu, and macOS.
2. **GUI build:** release build of `gui/nvb-gui` on Windows, Ubuntu, and macOS. Linux CI installs the system libraries listed above.

The workflow uploads binaries as Actions artifacts. A green build confirms the steps in that run; it does not prove GUI rendering on every platform. Windows GUI rendering has been manually checked; Linux/macOS rendering remains unverified in the current status documentation.

## Before submitting a change

- Read [CONTRIBUTING.md](../CONTRIBUTING.md).
- Inspect the affected crate and existing tests before editing.
- Add regression tests for behavior changes.
- Run formatting, tests, and the relevant build locally when possible.
- Update documentation when language, CLI, runtime, or platform behavior changes.
- Do not claim manual platform verification unless it was performed.
- Keep `Cargo.lock` synchronized with dependency changes.

## Troubleshooting

If a command fails:

1. Record the NVB commit, Rust toolchain version, operating system, command, and complete error output.
2. Determine whether the failure is a source error, missing native dependency, environment issue, or test regression.
3. Reproduce with the smallest relevant command or test.
4. Check recent CI runs and their job logs before attributing the failure.
5. Add a regression test when fixing a reproducible code defect.

Avoid making environment-wide changes solely to work around a project issue; prefer documented, project-scoped or CI-based reproduction where practical.
