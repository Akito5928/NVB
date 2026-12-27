# Contributing to NVB

Thank you for your interest in improving NVB. Bug reports, documentation fixes, tests, and focused code contributions are welcome.

## Before you start

1. Read the [main README](README.md) to understand the project and its current limitations.
2. Check [Implementation Status](docs/STATUS.md) and existing issues before proposing a new feature.
3. For substantial language or runtime changes, open an issue first to discuss semantics and compatibility.

Please distinguish between an implemented feature and a planned feature. In particular, NVB 1.0 uses a cooperative single-threaded model for Async/Await and Threading.

## Development environment

NVB is implemented in Rust and uses Cargo. A stable Rust toolchain is recommended.

Clone the repository and run the workspace checks:

    git clone https://github.com/Akito5928/NVB.git
    cd NVB
    cargo fmt --all -- --check
    cargo test --workspace

To build the regular CLI:

    cargo build --release --workspace

The GUI-enabled executable is a separate crate under gui/nvb-gui:

    cargo build --release --manifest-path gui/nvb-gui/Cargo.toml

The GUI build may require platform development libraries. See the GUI workflow in .github/workflows/ci.yml for the Linux dependencies used by CI.

## Pull requests

- Keep changes focused and explain the user-visible behavior.
- Add or update tests for behavior changes.
- Update documentation when syntax, runtime behavior, CLI behavior, or limitations change.
- Do not claim platform verification that was not actually performed.
- Keep Cargo.lock committed and update it when dependencies change.
- Avoid unrelated formatting or generated-file changes.

The CI workflow builds and tests the regular workspace on Windows, Linux, and macOS, and separately builds the GUI executable on those platforms.

## Reporting bugs

When filing a bug, include:
- NVB version and operating system.
- The smallest source file that reproduces the issue.
- The command you ran and the complete diagnostic or output.
- Expected behavior and actual behavior.

Please remove secrets, personal data, and private project content from reproductions.
