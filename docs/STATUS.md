# Implementation Status

**Current release: 1.0.0**

This document describes what is implemented, what is limited, and what remains planned. Features listed as implemented may still have runtime or platform qualifications; those are stated explicitly below.

## Implemented in v1.0

### Language and compiler
- Lexer with case-insensitive keywords, comments, line continuation, interpolated strings, and character literals.
- Parser with error recovery and positioned diagnostics.
- Semantic analysis for name resolution, duplicate declarations, type checking, argument validation, return checks, and null safety.
- Static types, local type inference, nullable types, null-coalescing, null-conditional access, and flow narrowing.
- Modules, namespaces, imports, top-level statements, and Sub Main entry points.
- Classes, single inheritance, interfaces, access modifiers, virtual dispatch, shared members, constructors, and properties.
- Enums, ParamArray, arrays, List, Dictionary, Set, Queue, and Stack.
- Lambdas, closures, delegates, generic classes/interfaces/module-level functions, and generic constraints.
- Cast operations, TypeOf, Using, exception handling, and Finally execution.
- AST-to-bytecode compilation and a stack-based virtual machine.

### Standard library
- Core functions, numeric operations, strings, and exception types.
- File and directory operations, environment information, and test assertions.
- JSON parsing, serialization, and manipulation.
- DateTime and TimeSpan.
- HTTP/HTTPS client, TCP, UDP, and DNS APIs.
- SQLite database access.
- HTTP server with routing, middleware, static files, cookies, and sessions.
- Hashing, HMAC, secure random values, GUID generation, and Base64.
- Bitmap graphics and a GUI widget model with events.

See [Standard Library](standard-library.md) and [GUI / Graphics / Async / Threading](gui.md) for API details and limitations.

### Async, threading, and GUI qualification

Async/Await and Threading APIs exist, but the runtime is **cooperative and single-threaded**. They do not provide parallel execution or task suspension. Async methods inside classes are not implemented.

The GUI-enabled executable is a separate crate. GUI windows have been manually checked on Windows; Linux and macOS GUI builds are compiled by CI, but their window rendering has not been manually verified.

### CLI

Implemented commands: new, init, run, build (partial), test, check, fmt, clean, version, and help.

The build command writes a bytecode listing, not a standalone executable. Package-management commands (add, remove, update, and package) are not implemented.

## Known limitations

| Area | Current limitation |
|---|---|
| Language | No Structure types, method/constructor/operator overloading, custom Get/Set accessors, events, ByRef, Decimal, or user-defined exception subclasses |
| Generics | Generic methods inside classes and explicit type arguments at call sites are not implemented |
| Projects | Multi-file project compilation is not implemented |
| Build output | The build command writes a text bytecode listing; it does not produce a standalone executable |
| Runtime | Reference-counted values can leak when reference cycles are created; there is no bytecode verifier for untrusted bytecode |
| Async | Await does not suspend; asynchronous I/O wrappers are blocking; execution is cooperative |
| Threading | Thread actions run cooperatively on the VM thread; there is no parallel execution |
| Standard library | No WebSocket, HTTPS server, typed JSON-to-class deserialization, or encryption/signature APIs |
| Tooling | No package manager, debugger, language server, GUI designer, optimizer, or fuzzing suite |
| Networking verification | HTTPS client support has not been verified against a real external server during development |
| GUI verification | Window rendering was manually checked on Windows only; Linux/macOS are build-checked by CI |

## Future work

Potential areas for post-1.0 development include:

1. Language completeness: Structure, overloads, custom properties, events, ByRef, and user-defined exceptions.
2. Larger projects: multi-file compilation and improved project/build artifacts.
3. Developer tooling: package management, debugger, language server, and GUI designer.
4. Runtime: true asynchronous suspension, parallel execution, cycle-safe memory management, bytecode verification, and performance work.
5. Quality: fuzzing, benchmarks, and broader platform-level verification.

These are areas for consideration, not a committed release schedule. Implementation status will be updated as features are completed and verified.
