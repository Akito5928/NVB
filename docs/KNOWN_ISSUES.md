# Known Issues and Verification Gaps

This document summarizes limitations known from the NVB 1.0 implementation and its current documentation. It is not a substitute for checking open GitHub issues or reproducing a reported problem.

## Language and project system

| Area | Current state / limitation |
|---|---|
| Project compilation | Only a single entry file is compiled; multi-file projects are not implemented. |
| Value types | Structure types are not implemented. |
| Overloading | Method, constructor, and operator overloading are not implemented. |
| Properties and events | Custom Get/Set accessors and events are not implemented. |
| Parameters | ByRef parameters are not implemented. |
| Exceptions | User-defined exception subclasses are not implemented. |
| Generics | Generic methods inside classes and explicit type arguments at call sites are not implemented. |

## Build and tooling

| Area | Current state / limitation |
|---|---|
| Build output | `nvb build` emits a text bytecode listing; it does not produce a standalone executable. |
| Packages | Package management is not implemented. |
| Debugging | A debugger is not implemented. |
| Editor integration | A language server is not implemented. |
| GUI design | A visual GUI designer is not implemented. |
| Optimization / robustness | An optimizer and fuzzing suite are not implemented. |

## Runtime

| Area | Current state / limitation |
|---|---|
| Async/Await | Cooperative, single-threaded behavior; Await does not suspend execution. |
| Async methods in classes | Not implemented. |
| I/O wrappers | Asynchronous I/O wrappers are blocking. |
| Threading | Thread actions execute cooperatively on the VM thread; there is no parallel execution. |
| Memory | Reference-counted values can leak when reference cycles are created. |
| Bytecode trust | There is no bytecode verifier for untrusted bytecode. |

## Standard library and networking

- WebSocket APIs are not implemented.
- An HTTPS server is not implemented.
- Typed JSON-to-class deserialization is not implemented.
- Encryption and digital-signature APIs are not implemented.
- HTTPS client support exists, but it has not been verified against a real external server during development.

## GUI and platform verification

- GUI windows have been manually checked on Windows.
- Linux and macOS GUI builds are compiled by CI, but their window rendering has not been manually verified.
- A successful GUI compilation is not evidence that native window rendering and interaction work correctly on that platform.

## Verification policy

Treat the following as distinct states:

- **Build-verified:** the code compiled in the relevant environment.
- **Test-verified:** automated tests passed.
- **Manually verified:** the behavior was exercised on the named platform.
- **Unverified:** no adequate test evidence is currently recorded.

Do not upgrade a claim from build-verified to manually verified without actually testing it.

## Reporting and updating

Check the [GitHub Issues](https://github.com/Akito5928/NVB/issues) page for newly reported problems. When fixing an item, add regression coverage where practical and update this file together with [Implementation Status](STATUS.md).

This list reflects the documented v1.0 baseline. New issues discovered later should be recorded with reproduction steps, affected version/platform, and verification status.
