# Syntax Reference

This page documents the language syntax supported by the current NVB implementation. It is a practical reference, not a promise that every Visual Basic language feature is available.

## General rules

- Keywords and identifiers are case-insensitive; names differing only by case collide in one scope.
- Newline ends a statement; an underscore at line end continues a statement.
- Newlines inside parentheses and brackets are ignored.
- An apostrophe starts a comment.
- Block terminators include End If, End Sub, End Function, End Module, End Namespace, End Select, End While, End Try, Next, and Loop.

## Declarations

    Dim count As Integer = 1
    Dim ratio = 2.5
    Dim names As New List<String>()
    Const Limit As Integer = 100

Top-level Dim declarations are globals. Declarations inside blocks are local.

## Types

Built-in types include Byte, Short, Integer (32-bit), Long (64-bit), Single, Double, Boolean, Char, String, Object, and Variant. Nullable types use T?.

Generic collection types include Array<T>, List<T>, and Dictionary<K,V>, as well as Set, Queue, and Stack.

Implicit conversions are limited to safe widening conversions. Narrowing conversions require explicit conversion functions such as CInt, CLng, CDbl, CSng, CByte, and CShort. Integer overflow raises OverflowException.

## Operators

From lower to higher precedence:

?? · Or OrElse Xor · And AndAlso · Not · = <> < <= > >= · & · + - · Mod · backslash · * / · unary - · ^

Exponentiation binds more tightly than unary minus, so -2 ^ 2 evaluates as -4. The / operator yields Double; backslash is integer division. Compound assignment operators include += -= *= /= &=.

## Statements and control flow

Supported statements include If / ElseIf / Else / End If and one-line If; Select Case; For, For Each, While, and Do ... Loop; Exit and Continue; Return; Print; Try / Catch / Finally; and Throw.

The For loop variable is a new variable scoped to the loop.

## Functions and modules

    Function Add(a As Integer, Optional b As Integer = 0) As Integer
        Return a + b
    End Function

    Module Main
        Sub Main()
            Print Add(2, 3)
        End Sub
    End Module

Function parameter and return types are required. Named arguments and optional parameters are supported. Sub returns no value. Module and Namespace group declarations; Private hides module members from outside the module.

## Null safety

    Dim title As String? = Nothing
    Dim shown As String = title ?? "Untitled"

    If title <> Nothing Then
        Print title.Length
    End If

Nullable values cannot be used where a non-null value is required unless the compiler can prove they are non-null.

## Classes and interfaces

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

        Public Sub New(name As String)
            Me.Name = name
        End Sub

        Public Sub Attack()
            Print Name & " attacks!"
        End Sub
    End Class

    Dim hero As New Player("Hero")

NVB supports single class inheritance, multiple implemented interfaces, MyBase, virtual methods, access modifiers, shared members, and object reference equality. Object types are non-null unless declared nullable.

## Enums, ParamArray, and collections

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

    Function Sum(ParamArray values() As Integer) As Integer
        Dim total As Integer = 0
        For Each value In values
            total += value
        Next
        Return total
    End Function

Enum values can be converted with CInt; enum parsing and value conversion are available through the enum APIs. Collections include List, Dictionary, Set, Queue, and Stack.

## Lambdas, generics, casts, and Using

    Dim square = Function(x As Integer) x * x

    Dim greet = Sub(name As String)
        Print "Hello, " & name
    End Sub

    Delegate Function Transformer(x As Integer) As Integer
    Dim transform As Func(Of Integer, Integer) = Function(x) x + 1

    Public Class Box(Of T)
        Public Value As T
    End Class

    If TypeOf value Is Dog Then
        Print CType(value, Dog).Name
    End If

    Using resource = New Resource()
        resource.Use()
    End Using

Lambdas support captured variables. Generics are supported for classes, interfaces, and module-level functions. Cast operations include CType, DirectCast, and TryCast. Using disposes values implementing the built-in IDisposable.

## Features documented separately

Async/Await and Task, Threading, Graphics, and GUI have dedicated documentation because their behavior has important runtime qualifications. See [GUI, Graphics, Async, and Threading](gui.md). Standard APIs are listed in [Standard Library](standard-library.md).

## Not implemented

The current implementation does not support Structure types, method/constructor/operator overloading, custom Get/Set property accessors, events, ByRef, Decimal, user-defined exception subclasses, or multi-file projects. Async and threading APIs exist but are cooperative; see the dedicated runtime documentation for details.
