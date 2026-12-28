# NVB Roadmap

This roadmap describes potential post-1.0 work areas. It is a planning aid, not a release schedule or a promise that every item will be implemented. Priorities may change after design review and testing.

## Current baseline

NVB 1.0.0 provides the language core, compiler, bytecode VM, CLI, standard-library features, graphics, and a separate GUI-enabled executable.

Before starting a roadmap item, review [Implementation Status](STATUS.md) and [Known Issues](KNOWN_ISSUES.md). A feature should move to "implemented" only after code, tests, and documentation support that claim.

## Priority 0 — Release quality and usability

- [ ] Re-run and verify the complete CI matrix on the current `main` revision.
- [ ] Review the installation and first-run path on Windows, Linux, and macOS.
- [ ] Publish reproducible release artifacts for supported operating systems.
- [ ] Document artifact naming, checksums, version selection, and upgrade guidance.
- [ ] Ensure Getting Started instructions match the actual released binaries and CLI behavior.

## Priority 1 — Project and build capabilities

- [ ] Design and implement multi-file project compilation.
- [ ] Define a stable project/build model and output layout.
- [ ] Replace bytecode-listing-only `nvb build` output with a usable build artifact.
- [ ] Define serialized bytecode format and compatibility/versioning policy, if required.

## Priority 2 — Language completeness

Potential language additions identified in the current implementation status:

- [ ] Structure/value types.
- [ ] Method, constructor, and operator overloading.
- [ ] Custom property Get/Set accessors.
- [ ] Events.
- [ ] ByRef parameters.
- [ ] User-defined exception subclasses.
- [ ] Generic methods inside classes and explicit type arguments at call sites.

Each addition requires a language design decision, parser/semantic/runtime implementation as applicable, tests, and documentation.

## Priority 3 — Runtime and standard library

- [ ] True asynchronous suspension and non-blocking I/O.
- [ ] A deliberate concurrency/parallel execution model.
- [ ] Cycle-safe memory management or another documented solution for reference cycles.
- [ ] Bytecode verification before executing untrusted serialized bytecode.
- [ ] Additional standard-library capabilities based on concrete use cases.

Async and concurrency must be designed as runtime semantics, not presented as complete merely because syntax or wrapper APIs exist.

## Priority 4 — Developer tooling

- [ ] Package manager and dependency model.
- [ ] Debugger.
- [ ] Language Server Protocol implementation.
- [ ] GUI designer / visual tooling.
- [ ] Optimizer, benchmark suite, and fuzzing infrastructure.

## Priority 5 — Platform and ecosystem confidence

- [ ] Manually verify GUI window rendering on Linux.
- [ ] Manually verify GUI window rendering on macOS.
- [ ] Verify HTTPS client behavior against real external endpoints with automated, repeatable tests.
- [ ] Expand integration tests and examples across supported platforms.

## Roadmap maintenance

When work is completed:

1. Add or update automated tests.
2. Update [STATUS.md](STATUS.md) and [KNOWN_ISSUES.md](KNOWN_ISSUES.md).
3. Update user documentation and examples.
4. Verify the relevant CI jobs.
5. Mark an item complete only when the evidence supports it.

Do not add speculative dates or version numbers without an explicit release decision.
