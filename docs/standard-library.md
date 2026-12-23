# Standard library (implemented subset)

| Namespace | Import | Available |
|---|---|---|
| Core | none | `Print`, `Console.ReadLine/Write/WriteLine`, `Input`, `Len Left Right Mid UCase LCase Trim Chr Asc IsNumeric`, `CInt CLng CDbl CSng CStr CBool CByte CShort`, `Math.*` (`PI E Abs Max Min Sign Sqrt Pow Floor Ceiling Round Truncate Sin Cos Tan Atan Atan2 Log Log10 Exp`), `Integer/Long/Double/Boolean.Parse`, `Integer.MaxValue/MinValue`, `Long.*`, `String.IsNullOrEmpty/Join/Empty`, exceptions |
| Collections | none | `Array<T>`, `List<T>` (Add Remove RemoveAt Insert Contains IndexOf Clear Sort Reverse ToArray Count, plus ForEach/Where/Select/Any/All taking lambdas; Array supports the same lambda methods), `Dictionary<K,V>` (ContainsKey Remove Clear Count Keys Values; `For Each` yields `.Key/.Value`), `Set<T>` (Add Remove Contains Clear Count Union Intersect Except), `Queue<T>` (Enqueue Dequeue Peek Contains Clear Count), `Stack<T>` (Push Pop Peek Contains Clear Count) |
| String members | none | `Length ToUpper ToLower Trim Contains StartsWith EndsWith IndexOf Replace Substring Split ToString` |
| NVB.IO | `Imports NVB.IO` | `File.ReadAllText WriteAllText AppendAllText Exists Delete ReadAllLines WriteAllLines`, `Directory.Exists CreateDirectory GetFiles`, `Path.Combine GetFileName GetExtension GetDirectoryName GetTempPath` |
| NVB.System | `Imports NVB.System` | `Environment.GetVariable NewLine OSName CurrentDirectory` |
| NVB.Testing | `Imports NVB.Testing` | `Assert.True False Equal NotEqual Fail` (throw `AssertionException`) |
| NVB.Graphics | `Imports NVB.Graphics` | `Bitmap`, `Color` ([details](gui.md)) |
| NVB.GUI | `Imports NVB.GUI` | widgets, `Application.Run`, `MessageBox.Show` ([details](gui.md)) |
| NVB.Threading | `Imports NVB.Threading` | `Thread`, `Mutex`, `AtomicInteger` ([details](gui.md)) |

`Task`, `Async` and `Await` need no import. Execution is cooperative: see [gui.md](gui.md).

Exception types: Exception, ArithmeticException, DivideByZeroException, OverflowException, IndexOutOfRangeException,
KeyNotFoundException, InvalidCastException, FormatException, ArgumentException, IOException, NullReferenceException,
InvalidOperationException, AssertionException. `ex.Message` is available.

Importing an unimplemented namespace is a compile error (NVB2006) so nothing silently pretends to work.

## NVB.JSON (`Imports NVB.JSON`)
`Json.Parse(text)`, `Json.ParseFile(path)`, `Json.NewObject()`, `Json.NewArray()`, `Json.Null()`, `Json.FromString/FromInteger/FromDouble/FromBoolean`,
`Json.Serialize(obj)` / `SerializePretty` (Dictionary with String keys, List/Array, numbers, strings, booleans, `JsonValue`), `Json.Deserialize(text)` (plain Dictionary/List values), `Json.WriteFile(path, value)`.
`JsonValue`: `Get(key)`, `At(i)`, `Has(key)`, `Set(key, value)`, `Add(value)`, `Remove`, `Keys()`, `AsString/AsInteger/AsLong/AsDouble/AsBoolean`, `ToString()`, `ToPrettyString()`, `ToObject()`; properties `Count`, `IsNull`, `IsObject`, `IsArray`, `Kind`.
Not implemented: conversion of JSON to typed class instances.

## DateTime / TimeSpan (no import needed)
`DateTime.Now/UtcNow/Today`, `DateTime.Create(y, m, d[, h, mi, s])`, `Parse("yyyy-MM-dd[ HH:mm[:ss[.fff]]]")`, `FromUnixSeconds`, `IsLeapYear`, `DaysInMonth`;
members `Year Month Day Hour Minute Second Millisecond DayOfWeek DayOfYear Date TimeOfDay`, `AddDays/Hours/Minutes/Seconds/Milliseconds/Months/Years`, `ToString(format)` (`yyyy MM dd HH hh mm ss fff tt MMM MMMM ddd dddd`), `ToUniversalTime()`, `ToLocalTime()`, `ToUnixSeconds()`.
`TimeSpan.FromDays/Hours/Minutes/Seconds/Milliseconds`, `TimeSpan.Zero`; `TotalDays/TotalHours/...`, `Days/Hours/...`. Operators: `DateTime ± TimeSpan`, `DateTime - DateTime`, `TimeSpan ± TimeSpan`, `TimeSpan * / Double`, comparisons.
A DateTime is a wall-clock value (microsecond resolution); only local/UTC conversion is offered, named time zones are not implemented.

## NVB.Net (`Imports NVB.Net`)
`Http.Get/GetString/Post/Put/Delete` (HTTP and HTTPS through rustls, redirects, chunked bodies), `HttpResponse` (`StatusCode`, `Ok`, `Text`, `Header(name)`, `Json()`); `Dns.Resolve(host)`;
`Tcp.Connect(host, port)` / `Tcp.Listen(port)` with `TcpClient` (`Send`, `ReceiveLine`, `Receive(n)`, `Close`, `Connected`) and `TcpServer` (`Accept`, `Port`); `Udp.Bind(port)` with `UdpSocket` (`SendTo`, `Receive(timeoutMs)`, `Port`).
Network failures raise `NetworkException`. Not implemented: WebSocket, request headers on the client, non-blocking I/O.
HTTPS was implemented with `rustls` but could not be exercised against a real server during development (no internet); please verify it in your environment.

## NVB.Data (`Imports NVB.Data`)
SQLite (bundled): `Db.Open(path | ":memory:")` -> `Database` with `Execute(sql, params...)`, `Query(sql, params...)` -> `DataReader`, `Scalar`, `QueryTable` (List of Dictionary), `Begin/Commit/Rollback`, `LastInsertId`, `Close`.
`DataReader`: `Read()`, `GetString/GetInteger/GetLong/GetDouble/GetBoolean/GetObject/IsNull(column index or name)`, `GetName`, `FieldCount`, `RowCount`. Parameters are positional `?`. Errors raise `SqlException`.

## NVB.Web (`Imports NVB.Web`)
`WebServer.Create(port)` (0 = any free port), `Get/Post/Put/Delete(path, handler)` with `:name` path parameters, `Use(middleware)` (return `Nothing` to continue, or a response), `StaticFiles(urlPrefix, directory)`, `Start()`, `HandleRequests(n)`, `Stop()`, `Port`.
Handlers take an `HttpRequest` (`Method`, `Path`, `Body`, `Query(k)`, `Header(k)`, `Param(k)`, `Cookie(k)`, `Json()`, `Session`) and return a String, `JsonValue`, List/Dictionary (as JSON) or a response from `Web.Json/Text/Html/Redirect/Status` (`WithHeader`, `WithCookie`, `WithStatus`).
The server handles one connection at a time. Not implemented: HTTPS server, WebSocket, async handlers. Session ids come from the operating-system random generator.

## NVB.Security (`Imports NVB.Security`)
`Hash.Sha256(text)`, `Hash.Sha1(text)`, `Hash.HmacSha256(key, text)` (lowercase hex), `Crypto.RandomInt(min, max)`, `Crypto.RandomHex(bytes)`, `Crypto.NewGuid()` (operating-system random numbers), `Crypto.Base64Encode/Base64Decode`, `Crypto.ConstantTimeEquals(a, b)`.
Web session ids use the same secure random source. Not implemented: symmetric/asymmetric encryption, signatures, certificates.
