# Language notes

The normative document is the *NVB Master Specification*. This file records how the implementation resolved
ambiguities and where it deliberately deviates (milestone 1).

| Topic | Decision |
|---|---|
| Entry point | top-level statements run first, then a parameterless `Sub Main` (top-level or in a Module) is called automatically |
| Global variables | top-level and module-level `Dim` are globals; block-level `Dim` are locals |
| Return types | required on `Function` (spec: inference optional). Subs return nothing |
| `/` vs `\` | `/` always Double; `\` integer division (integral operands only) |
| `^`, unary minus | `^` binds tighter than unary minus: `-2 ^ 2 = -4` |
| `+` on strings | allowed (`"a" + "b"`), `&` converts any value to text |
| Comparison | ordinal, case-sensitive string comparison |
| Nullable compare | `x = Nothing` / `x <> Nothing`; comparing `T?` with a `T` value is allowed (false when Nothing) |
| For loop variable | always a fresh variable; both bounds inclusive; `Step 0` is a runtime error |
| `Print` | space-separated arguments, newline appended; Boolean prints `True/False`, `Nothing` prints empty |
| Integer overflow | `OverflowException` (Integer 32-bit, Long 64-bit) |
| Single | stored as f64 rounded to f32 after each operation |
| Memory | reference counting (documented limitation: cycles can leak); GC choice remains open |
| Errors | codes: `NVB1xxx` syntax, `NVB2xxx` semantic, runtime exceptions by name |
| Classes | single inheritance, interfaces matched by name+signature, no overloading yet, object types are non-null unless declared `T?` |
