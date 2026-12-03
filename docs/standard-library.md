# Standard library (implemented subset)

| Namespace | Import | Available |
|---|---|---|
| Core | none | `Print`, `Console.ReadLine/Write/WriteLine`, `Input`, `Len Left Right Mid UCase LCase Trim Chr Asc IsNumeric`, `CInt CLng CDbl CSng CStr CBool CByte CShort`, `Math.*` (`PI E Abs Max Min Sign Sqrt Pow Floor Ceiling Round Truncate Sin Cos Tan Atan Atan2 Log Log10 Exp`), `Integer/Long/Double/Boolean.Parse`, `Integer.MaxValue/MinValue`, `Long.*`, `String.IsNullOrEmpty/Join/Empty`, exceptions |
| Collections | none | `Array<T>`, `List<T>` (Add Remove RemoveAt Insert Contains IndexOf Clear Sort Reverse ToArray Count, plus ForEach/Where/Select/Any/All taking lambdas; Array supports the same lambda methods), `Dictionary<K,V>` (ContainsKey Remove Clear Count Keys Values; `For Each` yields `.Key/.Value`), `Set<T>` (Add Remove Contains Clear Count Union Intersect Except), `Queue<T>` (Enqueue Dequeue Peek Contains Clear Count), `Stack<T>` (Push Pop Peek Contains Clear Count) |
| String members | none | `Length ToUpper ToLower Trim Contains StartsWith EndsWith IndexOf Replace Substring Split ToString` |
| NVB.IO | `Imports NVB.IO` | `File.ReadAllText WriteAllText AppendAllText Exists Delete ReadAllLines WriteAllLines`, `Directory.Exists CreateDirectory GetFiles`, `Path.Combine GetFileName GetExtension GetDirectoryName` |
| NVB.System | `Imports NVB.System` | `Environment.GetVariable NewLine OSName CurrentDirectory` |
| NVB.Testing | `Imports NVB.Testing` | `Assert.True False Equal NotEqual Fail` (throw `AssertionException`) |

Exception types: Exception, ArithmeticException, DivideByZeroException, OverflowException, IndexOutOfRangeException,
KeyNotFoundException, InvalidCastException, FormatException, ArgumentException, IOException, NullReferenceException,
InvalidOperationException, AssertionException. `ex.Message` is available.

Not implemented: JSON, Net, GUI, Graphics, Data (SQLite), Web, Threading, Security, DateTime/TimeSpan.
Importing those namespaces is a compile error (NVB2006) so nothing silently pretends to work.
