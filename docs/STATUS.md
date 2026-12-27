# Implementation status (version 1.0.0 release candidate)

Honest status against *NVB Master Specification 1.0 (rev 0.1)*. Nothing marked "not implemented" is
pretended to work: the compiler reports an explicit error (`NVB1090`, `NVB2006`, `NVB2090`, `NVB2091`).

## Implemented and tested
* Lexer (case-insensitive keywords, `'` comments, line continuation, interpolated strings, `"x"c`), parser with error recovery and positioned diagnostics (file, line, column, code, excerpt, hint).
* Semantic analysis: undeclared names, duplicate names (case-insensitive), type mismatch, safe widening vs explicit narrowing, Const protection, Boolean conditions, argument checking (optional/named), return checks, **null safety** (`T?`, `??`, `?.`, flow narrowing), Private module members, import checks.
* Compiler pipeline: AST → bytecode → VM (stack VM, call frames, globals, exceptions with `Finally` on return/break/continue/throw).
* **Classes (milestone 2):** `Class`, `Interface`, `MustInherit`, fields, auto-properties (`Property X As T = default`), constructors (`Sub New`), `Me`, `MyBase`, `Inherits` (single), `Implements`, `Overridable`/`Overrides`/`MustOverride`, `Shared` members, `Public/Private/Protected/Friend` checks, virtual dispatch, user `ToString`, reference equality.
* **Milestone 3:** `Enum` (explicit values, `<Flags>` with `Or`/`And`, comparison, `Parse`/`FromValue`, prints as member name, `CInt(e)` to integer), `ParamArray` (and `name() As T` array parameters), `Set<T>` (Add/Remove/Contains/Union/Intersect/Except/Count), `Queue<T>`, `Stack<T>`, `For Each` over all collections.
* **Milestone 4:** lambdas (`Function(x As Integer) x * x`, multi-line `Function`/`Sub` bodies, return-type inference) with real closures (captured variables are shared cells), `Func(Of ...)`/`Action(Of ...)` types, `Delegate` declarations, `f(x)` / `f.Invoke(x)`; **generics** for classes, interfaces and module-level functions (`Class Box(Of T)`, `Function First(Of T)(...)`, multiple type parameters, type-argument inference incl. lambdas, constraints `As Interface/Class/New`, nested generics, generic base classes/interfaces) implemented by monomorphization; `List.ForEach/Where/Select/Any/All`; `TypeOf x Is T`, `CType`, `DirectCast`, `TryCast` (class/interface/simple-type casts); `Using ... End Using` with the built-in `IDisposable` (disposes on normal exit, `Return`/`Exit`, and exceptions).
* **Milestone 5 (libraries):** NVB.JSON, DateTime/TimeSpan, NVB.Net (HTTP/HTTPS client, TCP, UDP, DNS), NVB.Data (SQLite), NVB.Web (HTTP server with routing, middleware, static files, cookies, sessions), NVB.Security (SHA-256/SHA-1/HMAC, secure random, Base64). Multi-line lambdas may now appear inside call parentheses. See [standard-library.md](standard-library.md).
* **Milestone 6:** NVB.Graphics, NVB.GUI widget model and events, `Async`/`Await`/`Task` and NVB.Threading (both cooperative, nothing runs in parallel). The window renderer (`gui/nvb-gui`) is checked by hand on Windows only. See [gui.md](gui.md) and [ACCEPTANCE.md](ACCEPTANCE.md).
* Language: Dim/Const/inference, all numeric types incl. checked overflow, Boolean, Char, String (`&`, interpolation), Select Case, For/For Each/While/Do, Function/Sub, Optional + named arguments, recursion, Module/Namespace, arrays, `List<T>`, `Dictionary<K,V>`, Try/Catch/Finally/Throw with exception hierarchy, top-level statements, `Sub Main` entry.
* Standard library slice: see [standard-library.md](standard-library.md).
* CLI: `new init run build(partial) test check fmt clean version help`.
* CI: build + test on Windows, Linux, macOS (`.github/workflows/ci.yml`). *Cross-platform results are only known after a GitHub Actions run; the code was developed and tested on Linux.*

## Not implemented (spec features still open)
| Area | Missing |
|---|---|
| Language | Structure, constructor/method overloading, operator overloading, Delegate/Event, `Result` type, `Enum` explicit base type is parsed but values are always 32-bit, properties with custom Get/Set, user-defined exceptions (`Inherits Exception`), generic *methods* inside classes, explicit type arguments at call sites (`F(Of Integer)(x)`), type inference for named (non-lambda) function return types, ByRef, `Decimal`, function return-type inference (return types are required), multi-file projects, `Result` type |
| Runtime | cycle-safe GC (values are reference counted; reference cycles between collections can leak), bytecode verifier for untrusted bytecode, serialized bytecode / native backend (`nvb build` writes only a text listing), real (parallel) threads, suspending async |
| Std library | Encryption/signatures, WebSocket, HTTPS server, typed JSON deserialization |
| Tooling | package manager (`add remove update package`, registry, lock file), debugger, language server, GUI designer |
| Quality | no performance work yet (string-keyed builtin dispatch, tree of `Rc` values); no fuzzing |

## Known limitations
* Compound assignment `a(i()) += 1` evaluates the target expression twice.
* Top-level variables used before their textual declaration are accepted (they hold their default until initialised).
* Null narrowing is flow-insensitive across loops and function calls (runtime still raises `NullReferenceException`).
* `Print a, b` separates with one space.
* `Single` values are held as rounded doubles, so printing one shows double precision digits (e.g. `2.200000047683716`).
* Variables named like a built-in class (`Path`, `File`, `Math`, ...) or a user class shadow that class (names are case-insensitive: `Dim player As New Player()` hides `Player`).
* A method cannot declare `Implements I.Method` per member; interface methods are matched by name and signature.
* Object fields are looked up by name at run time (slower than slot indexing).

## Road to 1.0 (suggested order)
1. Confirm the open items in [ACCEPTANCE.md](ACCEPTANCE.md).
2. ByRef, Structure, overloading, Get/Set properties, Event, user-defined exceptions.
3. Multi-file projects, serialized bytecode, `nvb build` artifacts.
4. Package manager, LSP, debugger.

## Not started (from the v0.3+ extension spec)
Structure, overloading (methods/constructors/operators), custom Get/Set properties, Event/RaiseEvent/AddHandler, ByRef, return-type inference, user-defined exceptions, `Result`, Decimal, cycle-safe GC, bytecode verification and serialization, native backend, multi-file projects, package manager and registry, debugger, language server, GUI designer, optimizer, fuzzing, benchmarks, `nvb doc/watch/debug/publish`.

## Notes on the milestone-4 features
* A `For` loop variable captured by a lambda is one shared variable (like Visual Basic): closures created in a loop all see its final value. Copy it into a `Dim` inside the loop to capture each value.
* A multi-line lambda cannot be written inside parentheses (the lexer ignores newlines there); assign it to a variable first.
* Generic bodies are type-checked per instantiation, so an error in an unused generic is not reported. Instances show as `Box<String>`. Generic classes cannot declare generic methods yet.
