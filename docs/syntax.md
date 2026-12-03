# Syntax reference (implemented subset)

* Keywords and identifiers are **case-insensitive**; names differing only by case collide in one scope.
* Newline ends a statement; ` _` at line end continues; newlines inside `(...)`/`[...]` are ignored; `'` starts a comment.
* Block ends: `End If/Sub/Function/Module/Namespace/Select/While/Try`, `Next`, `Loop`.

## Declarations
`Dim x As Integer = 1`, `Dim y = 2.5` (inferred), `Dim l As New List<String>()`, `Const K As Integer = 1`.
Top-level `Dim` are globals (visible in functions); declarations inside blocks are local.

## Types
Byte, Short, Integer (32-bit), Long (64-bit), Single, Double, Boolean, Char (`"x"c`), String, Object, Variant,
`T?` (nullable), `Array<T>`, `List<T>`, `Dictionary<K,V>`, Exception types.
Implicit conversions: safe widening only (Byte→Short→Integer→Long→Double, Integer→Single). Narrowing needs
`CInt`, `CLng`, `CDbl`, `CSng`, `CByte`, `CShort`. Integer overflow raises `OverflowException`.

## Operators (low → high precedence)
`??` · `Or OrElse Xor` · `And AndAlso` · `Not` · `= <> < <= > >=` · `&` · `+ -` · `Mod` · `\` · `* /` · unary `-` · `^`
(so `-2 ^ 2` = -4). `/` always yields Double; `\` is integer division. `+=  -=  *=  /=  &=` supported.

## Statements
`If/ElseIf/Else/End If` (and one-line `If c Then stmt`), `Select Case` (values, `a To b`, `Is >= x`, `Case Else`),
`For [As T] i = a To b [Step s]`, `For Each x In coll`, `While`, `Do [While|Until] ... Loop [While|Until]`,
`Exit For/While/Do/Function/Sub`, `Continue For/While/Do`, `Return`, `Try/Catch/Finally`, `Throw`, `Print a, b`.
The loop variable of `For` is always a new variable scoped to the loop.

## Functions
`Function F(a As Integer, Optional b As String = "x") As Long` — parameter and return types are required.
Named arguments (`F(b:="y", a:=1)`), optional parameters, recursion. `Sub` returns nothing.
`Module`/`Namespace` group declarations; `Private` hides module members from outside the module.

## Null safety
`Dim s As String? = Nothing`; `s ?? "default"`; `s?.Length`. Using a nullable where a non-null is required is a
compile error unless flow analysis proves it non-null (`If s <> Nothing Then ...`, early `If s = Nothing Then Return`).

## Classes and interfaces
```vb
Public Interface IAttackable
    Sub Attack()
End Interface

Public MustInherit Class Shape
    Public MustOverride Function Area() As Double
End Class

Public Class Player
    Implements IAttackable
    Public Property Name As String
    Public Property HP As Integer = 100
    Public Shared Count As Integer = 0
    Public Sub New(name As String)
        Me.Name = name
        Count += 1
    End Sub
    Public Sub Attack()
        Print Name & " attacks!"
    End Sub
End Class

Dim hero As New Player("Hero")
```
Single inheritance (`Inherits`), several interfaces (`Implements A, B`), `MyBase.New(...)` / `MyBase.Method()`,
`Overridable` + `Overrides`, `MustInherit`/`MustOverride`, `Shared`, access modifiers. Object types are non-null:
use `Player?` to allow `Nothing`. `=` on objects compares references. Overriding `ToString` customises `Print`, `&`
and interpolation. Fields and properties need an explicit `As Type`.

## Enums, ParamArray, collections
```vb
Public Enum Direction
    North
    East = 10
End Enum
<Flags>
Public Enum Permission
    None = 0
    Read
    Write
End Enum
Dim p As Permission = Permission.Read Or Permission.Write   ' prints "Read, Write"
Function Sum(ParamArray values() As Integer) As Integer
Dim q As New Queue<String>() : Dim s As New Set<Integer>() : Dim st As New Stack<Integer>()
```
Enum values convert to integers with `CInt(e)`; integers convert back with `EnumName.FromValue(n)` (not range-checked);
`EnumName.Parse("Name")` is case-insensitive. Iterating a `Stack` yields insertion order.

## Lambdas, generics, casts, Using
```vb
Dim square = Function(x As Integer) x * x
Dim greet = Sub(name As String)
    Print "Hello, " & name
End Sub
Delegate Function Transformer(x As Integer) As Integer
Dim f As Func(Of Integer, Integer) = Function(x) x + 1       ' parameter types inferred from the target type

Public Class Box(Of T As IComparable)                         ' constraints: As Type / As New
    Public Value As T
End Class
Function Map(Of T, R)(items As List(Of T), f As Func(Of T, R)) As List(Of R)

If TypeOf a Is Dog Then Print CType(a, Dog).Name
Dim d = TryCast(a, Dog)                                       ' Dog? (Nothing when it does not match)
Using r = New Resource()                                      ' Resource Implements IDisposable
    r.Use()
End Using
```
Both `List<T>` and `List(Of T)` spellings are accepted.

## Not implemented (parse error NVB1090 / semantic NVB2090-2091)
Structure, Async/Await, ByRef, ParamArray, Decimal, DateTime,
TimeSpan, Set/Queue/Stack.
