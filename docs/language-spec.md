# Language Design Notes

This document records the language semantics and implementation decisions of NVB 1.0. It complements the user-facing [Syntax Reference](syntax.md) and [Implementation Status](STATUS.md).

The original NVB Master Specification referenced during early development is not present in the current repository. Accordingly, this document is an implementation note, not a claim that the original master specification is available or fully implemented. The current source of truth for shipped behavior is the implementation together with the versioned documentation and tests.

## Current implementation decisions

| Topic | Decision |
|---|---|
| Entry point | Top-level statements run first, then a parameterless Sub Main (top-level or in a Module) is called automatically |
| Global variables | Top-level and module-level Dim are globals; block-level Dim are locals |
| Return types | Required on Function; Sub returns nothing |
| Division | / always yields Double; backslash is integer division for integral operands |
| Exponentiation | ^ binds more tightly than unary minus: -2 ^ 2 = -4 |
| String operations | + concatenates strings; & converts values to text |
| Comparison | String comparison is ordinal and case-sensitive |
| Nullable comparison | x = Nothing / x <> Nothing; comparing T? with a T value is allowed and false when the nullable is Nothing |
| For loop | Loop bounds are inclusive; Step 0 is a runtime error; loop variable is scoped to the loop |
| Print | Arguments are separated by one space; a newline is appended; Boolean prints as True/False and Nothing as empty |
| Integer overflow | Raises OverflowException; Integer is 32-bit and Long is 64-bit |
| Single | Stored as f64 and rounded to f32 after each operation |
| Memory | Reference counting; reference cycles can leak |
| Diagnostics | Syntax codes use NVB1xxx; semantic codes use NVB2xxx; runtime failures use exception names |
| Classes | Single inheritance; interfaces match by name and signature; method/constructor/operator overloading is not implemented |
| Async and threads | Cooperative single-threaded behavior; no task suspension or parallel execution |

For feature coverage and known deviations, see [Implementation Status](STATUS.md). Runtime-specific behavior is described in [GUI, Graphics, Async, and Threading](gui.md).
