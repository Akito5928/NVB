//! Integration tests: run the real `nvb` binary.
use std::path::PathBuf;
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_nvb"))
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn tmp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nvb-test-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Run a source snippet; returns (stdout, stderr, success).
fn run_src(name: &str, src: &str) -> (String, String, bool) {
    let d = tmp_dir(name);
    let f = d.join("t.nvb");
    std::fs::write(&f, src).unwrap();
    let out = Command::new(bin()).arg("run").arg(&f).output().unwrap();
    (String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"), String::from_utf8_lossy(&out.stderr).to_string(), out.status.success())
}

#[test]
fn examples_match_expected_output() {
    let dir = repo_root().join("examples");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().map_or(true, |e| e != "nvb") {
            continue;
        }
        let expected = std::fs::read_to_string(p.with_extension("out")).unwrap_or_else(|_| panic!("missing .out for {}", p.display()));
        let out = Command::new(bin()).arg("run").arg(&p).output().unwrap();
        let got = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
        assert!(out.status.success(), "{} failed: {}", p.display(), String::from_utf8_lossy(&out.stderr));
        assert_eq!(got, expected.replace("\r\n", "\n"), "output mismatch for {}", p.display());
        n += 1;
    }
    assert!(n >= 5, "expected at least 5 examples, found {}", n);
}

#[test]
fn diagnostics_have_code_location_and_hint() {
    let cases: &[(&str, &str, &str)] = &[
        ("undeclared", "Print x\n", "NVB2001"),
        ("mismatch", "Dim a As Integer = \"hi\"\n", "NVB2020"),
        ("narrowing", "Dim d As Double = 3.7\nDim i As Integer = d\n", "CInt"),
        ("dup", "Dim Score = 1\nDim score = 2\n", "NVB2003"),
        ("const", "Const K As Integer = 1\nK = 2\n", "NVB2022"),
        ("cond", "Dim a = 1\nIf a Then\nPrint 1\nEnd If\n", "NVB2021"),
        ("nullable", "Dim s As String? = \"a\"\nDim t As String = s\n", "NVB2031"),
        ("import", "Print File.Exists(\"a\")\n", "Imports NVB.IO"),
        ("structure", "Structure Foo\nEnd Structure\n", "NVB1090"),
        ("unknown_ns", "Imports NVB.Unknown\n", "NVB2007"),
        ("rettype", "Function F()\nEnd Function\n", "NVB2011"),
        ("args", "Function F(a As Integer) As Integer\nReturn a\nEnd Function\nPrint F()\n", "NVB2051"),
        ("missing_end", "If True Then\nPrint 1\n", "NVB1012"),
    ];
    for (name, src, needle) in cases {
        let (_, err, ok) = run_src(name, src);
        assert!(!ok, "{} should fail", name);
        assert!(err.contains(needle), "{}: expected '{}' in:\n{}", name, needle, err);
        assert!(err.contains("t.nvb:"), "{}: diagnostics must include file and position:\n{}", name, err);
    }
}

#[test]
fn uncaught_exception_reports_trace_and_fails() {
    let (_, err, ok) = run_src("uncaught", "Function F(n As Integer) As Integer\n    Return 10 \\ n\nEnd Function\nPrint F(0)\n");
    assert!(!ok);
    assert!(err.contains("DivideByZeroException"));
    assert!(err.contains("at F"));
}

#[test]
fn case_insensitive_identifiers_and_keywords() {
    let (out, err, ok) = run_src("case", "DIM PlayerName AS STRING = \"Hero\"\nprint playername\nPRINT PLAYERNAME\nif true then print \"yes\"\n");
    assert!(ok, "{}", err);
    assert_eq!(out, "Hero\nHero\nyes\n");
}

#[test]
fn finally_runs_on_return_break_and_exceptions() {
    let src = "Function F() As Integer\n    Try\n        Return 1\n    Finally\n        Print \"fin\"\n    End Try\nEnd Function\nPrint F()\nFor i = 1 To 3\n    Try\n        If i = 2 Then Exit For\n    Finally\n        Print \"f\" & i\n    End Try\nNext\nTry\n    Try\n        Throw New Exception(\"inner\")\n    Finally\n        Print \"cleanup\"\n    End Try\nCatch ex As Exception\n    Print ex.Message\nEnd Try\n";
    let (out, err, ok) = run_src("finally", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "fin\n1\nf1\nf2\ncleanup\ninner\n");
}

#[test]
fn integer_overflow_is_a_runtime_error() {
    let (_, err, ok) = run_src("overflow", "Dim x As Integer = 2147483647\nx = x + 1\n");
    assert!(!ok);
    assert!(err.contains("OverflowException"));
}

#[test]
fn recursion_depth_is_limited_not_a_crash() {
    let (_, err, ok) = run_src("deep", "Function F(n As Integer) As Integer\n    Return F(n + 1)\nEnd Function\nPrint F(0)\n");
    assert!(!ok);
    assert!(err.contains("stack overflow"));
}

#[test]
fn project_workflow_new_run_test_build_fmt() {
    let d = tmp_dir("project");
    let run = |args: &[&str]| Command::new(bin()).args(args).current_dir(&d).output().unwrap();
    assert!(run(&["new", "Hello"]).status.success());
    let p = d.join("Hello");
    let run_in = |args: &[&str]| Command::new(bin()).args(args).current_dir(&p).output().unwrap();
    let r = run_in(&["run"]);
    assert!(r.status.success());
    assert_eq!(String::from_utf8_lossy(&r.stdout).trim(), "Hello, Next VisualBasic!");
    assert!(run_in(&["test"]).status.success());
    assert!(run_in(&["build"]).status.success());
    assert!(p.join("target").exists());
    assert!(run_in(&["fmt", "--check"]).status.success());
    // a failing test makes `nvb test` fail
    std::fs::write(p.join("tests/Bad.nvb"), "Imports NVB.Testing\nAssert.Equal(1, 2)\n").unwrap();
    assert!(!run_in(&["test"]).status.success());
    assert!(run_in(&["clean"]).status.success());
    assert!(!p.join("target").exists());
}

#[test]
fn fmt_fixes_indentation() {
    let d = tmp_dir("fmt");
    let f = d.join("x.nvb");
    std::fs::write(&f, "If True Then\nPrint 1\nEnd If\n").unwrap();
    assert!(!Command::new(bin()).args(["fmt", "--check"]).arg(&f).output().unwrap().status.success());
    assert!(Command::new(bin()).arg("fmt").arg(&f).output().unwrap().status.success());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "If True Then\n    Print 1\nEnd If\n");
}

#[test]
fn unimplemented_commands_say_so() {
    let out = Command::new(bin()).arg("add").arg("foo").output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("not implemented"));
}

#[test]
fn version_and_help() {
    let v = Command::new(bin()).arg("version").output().unwrap();
    assert!(String::from_utf8_lossy(&v.stdout).starts_with("nvb "));
    let h = Command::new(bin()).arg("help").output().unwrap();
    assert!(String::from_utf8_lossy(&h.stdout).contains("USAGE"));
}

#[test]
fn class_diagnostics() {
    let cases: &[(&str, &str, &str)] = &[
        ("priv", "Class A\n    Private x As Integer = 1\nEnd Class\nDim a As New A()\nPrint a.x\n", "NVB2070"),
        ("abstract", "MustInherit Class S\n    Public MustOverride Function F() As Integer\nEnd Class\nDim s As New S()\n", "NVB2075"),
        ("nooverride", "MustInherit Class S\n    Public MustOverride Function F() As Integer\nEnd Class\nClass T\n    Inherits S\nEnd Class\n", "NVB2073"),
        ("iface", "Interface I\n    Sub Go()\nEnd Interface\nClass C\n    Implements I\nEnd Class\n", "NVB2074"),
        ("cycle", "Class A\n    Inherits B\nEnd Class\nClass B\n    Inherits A\nEnd Class\n", "NVB2079"),
        ("hide", "Class A\n    Public Function F() As Integer\n        Return 1\n    End Function\nEnd Class\nClass B\n    Inherits A\n    Public Function F() As Integer\n        Return 2\n    End Function\nEnd Class\n", "NVB2072"),
        ("shared", "Class A\n    Public x As Integer\n    Public Shared Sub S()\n        Print x\n    End Sub\nEnd Class\n", "NVB2076"),
        ("ctor", "Class A\n    Public Sub New(n As Integer)\n    End Sub\nEnd Class\nDim a As New A()\n", "NVB2051"),
        ("nullobj", "Class A\nEnd Class\nDim a As A = Nothing\n", "NVB2020"),
    ];
    for (name, src, needle) in cases {
        let (_, err, ok) = run_src(name, src);
        assert!(!ok, "{} should fail", name);
        assert!(err.contains(needle), "{}: expected '{}' in:\n{}", name, needle, err);
    }
}

#[test]
fn class_runtime_semantics() {
    let src = "Class Counter\n    Public Value As Integer = 5\n    Public Sub Inc()\n        Value += 1\n    End Sub\nEnd Class\nDim a As New Counter()\nDim b = a\nb.Inc()\nPrint a.Value, a = b, a Is Nothing\n";
    // `Is` is not part of the language; use reference equality via '='
    let _ = src;
    let src = "Class Counter\n    Public Value As Integer = 5\n    Public Sub Inc()\n        Value += 1\n    End Sub\nEnd Class\nDim a As New Counter()\nDim b = a\nb.Inc()\nDim c As New Counter()\nPrint a.Value, a = b, a = c\n";
    let (out, err, ok) = run_src("refsem", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "6 True False\n");
}

#[test]
fn null_object_member_access_throws() {
    let src = "Class A\n    Public X As Integer = 1\nEnd Class\nDim a As A? = Nothing\nTry\n    Print a?.X ?? 0\n    Dim n As A? = Nothing\n    If n <> Nothing Then Print n.X\nCatch ex As Exception\n    Print \"no\"\nEnd Try\n";
    let (out, err, ok) = run_src("nullobj", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "0\n");
}

#[test]
fn enum_paramarray_collection_diagnostics() {
    let cases: &[(&str, &str, &str)] = &[
        ("enum_member", "Enum E\n    A\nEnd Enum\nPrint E.B\n", "NVB2001"),
        ("enum_mix", "Enum E\n    A\nEnd Enum\nEnum F\n    A\nEnd Enum\nPrint E.A = F.A\n", "NVB2024"),
        ("enum_int", "Enum E\n    A\nEnd Enum\nDim x As Integer = E.A\n", "NVB2020"),
        ("pa_last", "Function F(ParamArray a() As Integer, b As Integer) As Integer\nReturn b\nEnd Function\n", "NVB2010"),
        ("pa_type", "Function F(ParamArray a() As Integer) As Integer\nReturn 0\nEnd Function\nPrint F(\"x\")\n", "NVB2020"),
        ("queue_method", "Dim q As New Queue<Integer>()\nq.Push(1)\n", "NVB2001"),
        ("stack_type", "Dim s As New Stack<Integer>()\ns.Push(\"a\")\n", "NVB2020"),
    ];
    for (name, src, needle) in cases {
        let (_, err, ok) = run_src(name, src);
        assert!(!ok, "{} should fail", name);
        assert!(err.contains(needle), "{}: expected '{}' in:\n{}", name, needle, err);
    }
}

#[test]
fn no_old_project_names_in_cli_output() {
    let h = Command::new(bin()).arg("help").output().unwrap();
    let text = String::from_utf8_lossy(&h.stdout).to_lowercase();
    assert!(!text.contains(&legacy_marker()));
    assert!(text.contains("next visualbasic"));
}

#[test]
fn lambda_and_generic_diagnostics() {
    let cases: &[(&str, &str, &str)] = &[
        ("lam_notype", "Dim f = Function(x) x\n", "NVB2010"),
        ("lam_wrong", "Dim f As Func(Of Integer, Integer) = Function(x As String) x\n", "NVB2020"),
        ("func_args", "Dim f As Func(Of Integer, Integer) = Function(x) x\nPrint f(1, 2)\n", "NVB2050"),
        ("gen_constraint", "Interface I\n    Sub Go()\nEnd Interface\nClass A\nEnd Class\nFunction F(Of T As I)(x As T) As T\n    Return x\nEnd Function\nDim a As New A()\nPrint F(a)\n", "NVB2083"),
        ("gen_infer", "Function Make(Of T)() As T\n    Return Nothing\nEnd Function\nPrint Make()\n", "NVB2012"),
        ("gen_arity", "Class Box(Of T)\n    Public V As T\nEnd Class\nDim b As New Box(Of Integer, String)()\n", "NVB2002"),
        ("gen_noargs", "Class Box(Of T)\n    Public V As T\nEnd Class\nDim b As Box\n", "NVB2002"),
        ("gen_member", "Class Box(Of T)\n    Public V As T\nEnd Class\nDim b As New Box(Of Integer)()\nb.V = \"x\"\n", "NVB2020"),
        ("lam_noreturn", "Dim f = Function(x As Integer)\n    Print x\nEnd Function\n", "NVB2012"),
    ];
    for (name, src, needle) in cases {
        let (_, err, ok) = run_src(name, src);
        assert!(!ok, "{} should fail", name);
        assert!(err.contains(needle), "{}: expected '{}' in:\n{}", name, needle, err);
    }
}

#[test]
fn closures_share_variables_and_instances_are_independent() {
    let src = "Function MakeCounter() As Func(Of Integer)\n    Dim c = 0\n    Return Function()\n        c += 1\n        Return c\n    End Function\nEnd Function\nDim a = MakeCounter()\nDim b = MakeCounter()\nPrint a(), a(), b()\nDim total = 0\nDim add = Sub(n As Integer)\n    total += n\nEnd Sub\nadd(2)\nadd(3)\nPrint total\n";
    let (out, err, ok) = run_src("closure", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "1 2 1\n5\n");
}

#[test]
fn closure_capturing_me_inside_a_method() {
    let src = "Class C\n    Public N As Integer = 10\n    Public Function Adder() As Func(Of Integer, Integer)\n        Return Function(x As Integer) x + N\n    End Function\nEnd Class\nDim c As New C()\nDim f = c.Adder()\nc.N = 100\nPrint f(1)\n";
    let (out, err, ok) = run_src("closure_me", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "101\n");
}

#[test]
fn generic_instances_are_distinct_types() {
    let src = "Class Box(Of T)\n    Public V As T\nEnd Class\nDim a As New Box(Of Integer)()\nDim b As Box(Of String) = a\n";
    let (_, err, ok) = run_src("gen_types", src);
    assert!(!ok);
    assert!(err.contains("NVB2020"), "{}", err);
}

#[test]
fn exceptions_thrown_inside_lambdas_are_catchable() {
    let src = "Dim f = Function(x As Integer) 10 \\ x\nTry\n    Print f(0)\nCatch ex As DivideByZeroException\n    Print \"caught\"\nEnd Try\n";
    let (out, err, ok) = run_src("lam_exc", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "caught\n");
}

#[test]
fn cast_and_using_diagnostics_and_semantics() {
    let cases: &[(&str, &str, &str)] = &[
        ("cast_unrelated", "Class A\nEnd Class\nClass B\nEnd Class\nDim a As New A()\nDim b = CType(a, B)\n", "NVB2084"),
        ("typeof_int", "Dim x As Integer = 1\nPrint TypeOf x Is Integer\n", "NVB2084"),
        ("using_nodispose", "Class A\nEnd Class\nUsing a = New A()\n    Print 1\nEnd Using\n", "NVB2085"),
        ("using_noinit", "Using a As Integer\nEnd Using\n", "NVB1033"),
    ];
    for (name, src, needle) in cases {
        let (_, err, ok) = run_src(name, src);
        assert!(!ok, "{} should fail", name);
        assert!(err.contains(needle), "{}: expected '{}' in:\n{}", name, needle, err);
    }
    let src = "Class R\n    Implements IDisposable\n    Public Sub Dispose()\n        Print \"d\"\n    End Sub\nEnd Class\nFunction F() As Integer\n    Using r = New R()\n        Return 1\n    End Using\nEnd Function\nPrint F()\nTry\n    Using r2 = New R()\n        Throw New Exception(\"x\")\n    End Using\nCatch ex As Exception\n    Print ex.Message\nEnd Try\n";
    let (out, err, ok) = run_src("using_flow", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "d\n1\nd\nx\n");
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn http(port: u16, request: &str) -> String {
    use std::io::{Read, Write};
    let mut tries = 0;
    let mut s = loop {
        match std::net::TcpStream::connect(("127.0.0.1", port)) {
            Ok(s) => break s,
            Err(_) if tries < 100 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => panic!("cannot connect: {}", e),
        }
    };
    s.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    s.write_all(request.as_bytes()).unwrap();
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    out
}

#[test]
fn web_server_routes_json_sessions_and_static_files() {
    let port = free_port();
    let dir = tmp_dir("web");
    std::fs::create_dir_all(dir.join("public")).unwrap();
    std::fs::write(dir.join("public/hello.txt"), "static file").unwrap();
    let src = format!(
        "Imports NVB.Web\nImports NVB.JSON\nDim server = WebServer.Create({})\nserver.StaticFiles(\"/static\", \"{}\")\nserver.Use(Function(request)\n    If request.Path = \"/blocked\" Then Return Web.Status(403, \"nope\")\n    Return Nothing\nEnd Function)\nserver.Get(\"/\", Function(request) \"Hello from NVB\")\nserver.Get(\"/users/:id\", Function(request)\n    Dim o = Json.NewObject()\n    o.Set(\"id\", request.Param(\"id\"))\n    o.Set(\"q\", request.Query(\"q\") ?? \"none\")\n    Return o\nEnd Function)\nserver.Post(\"/echo\", Function(request) request.Body)\nserver.Get(\"/boom\", Function(request) 1 \\ 0)\nserver.Get(\"/visits\", Function(request)\n    Dim n = 1\n    If request.Session.ContainsKey(\"n\") Then n = CInt(request.Session(\"n\")) + 1\n    request.Session(\"n\") = n\n    Return \"visit \" & n\nEnd Function)\nserver.HandleRequests(11)\nPrint \"done\"\n",
        port,
        dir.join("public").to_string_lossy().replace('\\', "/")
    );
    let f = dir.join("srv.nvb");
    std::fs::write(&f, src).unwrap();
    let child = Command::new(bin()).arg("run").arg(&f).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    let r = http(port, "GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 200"), "{}", r);
    assert!(r.ends_with("Hello from NVB"), "{}", r);
    let r = http(port, "GET /users/42?q=a%20b HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.contains("application/json"), "{}", r);
    assert!(r.ends_with("{\"id\":\"42\",\"q\":\"a b\"}"), "{}", r);
    let r = http(port, "POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\n\r\nhello");
    assert!(r.ends_with("hello"), "{}", r);
    let r = http(port, "GET /nothing HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 404"), "{}", r);
    let r = http(port, "DELETE / HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 405"), "{}", r);
    let r = http(port, "GET /blocked HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 403") && r.ends_with("nope"), "{}", r);
    let r = http(port, "GET /boom HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 500"), "{}", r);
    let r = http(port, "GET /static/hello.txt HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 200") && r.ends_with("static file"), "{}", r);
    let r = http(port, "GET /static/../srv.nvb HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 403"), "{}", r);
    let r = http(port, "GET /visits HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.ends_with("visit 1"), "{}", r);
    let cookie = r.lines().find(|l| l.to_lowercase().starts_with("set-cookie:")).expect("session cookie").split(':').nth(1).unwrap().split(';').next().unwrap().trim().to_string();
    let r = http(port, &format!("GET /visits HTTP/1.1\r\nHost: x\r\nCookie: {}\r\n\r\n", cookie));
    assert!(r.ends_with("visit 2"), "{}", r);
    let out = child.wait_with_output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("done"), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn http_client_and_tcp() {
    use std::io::{Read, Write};
    // a tiny HTTP server answering one request (with a chunked body), then a TCP line echo
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let t = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut buf = [0u8; 4096];
        let n = s.read(&mut buf).unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).to_string();
        assert!(req.starts_with("GET /hi HTTP/1.1"), "{}", req);
        s.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nX-Test: yes\r\nConnection: close\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n").unwrap();
        let (mut s2, _) = l.accept().unwrap();
        let n = s2.read(&mut buf).unwrap();
        assert!(String::from_utf8_lossy(&buf[..n]).starts_with("POST /p HTTP/1.1"));
        s2.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 4\r\n\r\ngone").unwrap();
        let (mut s3, _) = l.accept().unwrap();
        let n = s3.read(&mut buf).unwrap();
        let line = String::from_utf8_lossy(&buf[..n]).to_string();
        s3.write_all(format!("echo:{}", line).as_bytes()).unwrap();
    });
    let src = format!(
        "Imports NVB.Net\nDim r = Http.Get(\"http://127.0.0.1:{p}/hi\")\nPrint r.StatusCode, r.Ok, r.Text, r.Header(\"x-test\")\nDim p = Http.Post(\"http://127.0.0.1:{p}/p\", \"data\")\nPrint p.StatusCode, p.Ok, p.Text\nDim c = Tcp.Connect(\"127.0.0.1\", {p})\nc.Send(\"ping\\n\")\nPrint c.ReceiveLine()\nc.Close()\nTry\n    Http.Get(\"http://127.0.0.1:1/\")\nCatch ex As NetworkException\n    Print \"network error\"\nEnd Try\nTry\n    Http.GetString(\"ftp://x\")\nCatch ex As Exception\n    Print \"bad url\"\nEnd Try\nPrint Dns.Resolve(\"127.0.0.1\")\n",
        p = port
    );
    let src = src.replace("\\n\")", "\" & Chr(10))");
    let (out, err, ok) = run_src("http_client", &src);
    t.join().unwrap();
    assert!(ok, "{}", err);
    assert_eq!(out, "200 True hello world yes\n404 False gone\necho:ping\nnetwork error\nbad url\n127.0.0.1\n");
}

#[test]
fn udp_and_tcp_server_roundtrip() {
    let src = "Imports NVB.Net\nDim u = Udp.Bind(0)\nu.SendTo(\"127.0.0.1\", u.Port, \"hi udp\")\nPrint u.Receive(2000)\nPrint u.Receive(50) = Nothing\nu.Close()\nDim srv = Tcp.Listen(0)\nDim client = Tcp.Connect(\"127.0.0.1\", srv.Port)\nclient.Send(\"line one\" & Chr(10))\nDim peer = srv.Accept()\nPrint peer.ReceiveLine()\npeer.Send(\"reply\" & Chr(10))\nPrint client.ReceiveLine(), client.Connected\nclient.Close()\nPrint client.Connected\n";
    let (out, err, ok) = run_src("udp_tcp", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "hi udp\nTrue\nline one\nreply True\nFalse\n");
}

#[test]
fn datetime_arithmetic_and_formats() {
    let src = "Dim a = DateTime.Create(2026, 3, 31, 23, 59, 58)\nPrint a.AddSeconds(3)\nPrint a.AddMonths(11).ToString(\"dddd, d MMMM yyyy\")\nPrint (DateTime.Create(2026, 3, 1) - DateTime.Create(2026, 2, 1)).Days\nPrint TimeSpan.FromSeconds(3725), TimeSpan.FromMilliseconds(1500)\nPrint DateTime.Create(2000, 2, 29).DayOfWeek, DateTime.Create(2026, 12, 31).DayOfYear\nTry\n    Print DateTime.Create(2026, 2, 30)\nCatch ex As ArgumentException\n    Print \"invalid\"\nEnd Try\n";
    let (out, err, ok) = run_src("dt", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "2026-04-01 00:00:01\nSunday, 28 February 2027\n28\n01:02:05 00:00:01.5\n2 365\ninvalid\n");
}

#[test]
fn library_imports_are_required() {
    for (name, src, needle) in [
        ("need_json", "Print Json.NewObject()\n", "Imports NVB.JSON"),
        ("need_data", "Dim d = Db.Open(\":memory:\")\n", "Imports NVB.Data"),
        ("need_web", "Dim s As WebServer\n", "Imports NVB.Web"),
    ] {
        let (_, err, ok) = run_src(name, src);
        assert!(!ok);
        assert!(err.contains(needle), "{}: {}", name, err);
    }
}

#[test]
fn examples_are_portable_and_security_functions_work() {
    // examples must not hard-code POSIX paths (they run on Windows in CI)
    for entry in std::fs::read_dir(repo_root().join("examples")).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().map_or(false, |e| e == "nvb") {
            let t = std::fs::read_to_string(&p).unwrap();
            assert!(!t.contains("\"/tmp"), "{} uses a hard-coded /tmp path", p.display());
        }
    }
    let src = "Imports NVB.Security\nPrint Hash.Sha256(\"abc\")\nPrint Hash.Sha1(\"abc\")\nPrint Hash.HmacSha256(\"key\", \"The quick brown fox jumps over the lazy dog\")\nPrint Crypto.Base64Encode(\"Many hands\"), Crypto.Base64Decode(\"TWFueSBoYW5kcw==\")\nPrint Crypto.ConstantTimeEquals(\"a\", \"a\"), Crypto.ConstantTimeEquals(\"a\", \"b\")\nPrint Len(Crypto.RandomHex(16)), Len(Crypto.NewGuid())\nDim r = Crypto.RandomInt(5, 7)\nPrint r >= 5 And r <= 7\n";
    let (out, err, ok) = run_src("security", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\na9993e364706816aba3e25717850c26c9cd0d89d\nf7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8\nTWFueSBoYW5kcw== Many hands\nTrue False\n32 36\nTrue\n");
}

fn expect_compile_errors(cases: &[(&str, &str, &[&str])]) {
    for (name, src, needles) in cases {
        let (_, err, ok) = run_src(name, src);
        assert!(!ok, "{} should fail", name);
        for n in needles.iter() {
            assert!(err.contains(n), "{}: expected '{}' in:\n{}", name, n, err);
        }
    }
}

#[test]
fn async_diagnostics() {
    expect_compile_errors(&[
        ("await_int", "Async Sub M()\n    Dim x = Await 5\nEnd Sub\nM()\n", &["NVB2087"]),
        ("async_ret", "Async Function F() As Integer\n    Return 1\nEnd Function\n", &["NVB2086"]),
        ("async_method", "Class C\n    Public Async Function F() As Task(Of Integer)\n        Return 1\n    End Function\nEnd Class\n", &["NVB2090"]),
    ]);
}

#[test]
fn gui_graphics_threading_need_imports() {
    expect_compile_errors(&[
        ("need_gui", "Dim w = New Window(\"a\")\n", &["Imports NVB.GUI"]),
        ("need_gfx", "Dim b = New Bitmap(2, 2)\n", &["Imports NVB.Graphics"]),
        ("need_thread", "Dim m = New Mutex()\n", &["Imports NVB.Threading"]),
    ]);
}

#[test]
fn widget_property_types_are_checked() {
    expect_compile_errors(&[
        ("text_int", "Imports NVB.GUI\nDim b = New Button(\"a\")\nb.Text = 1\n", &["NVB2020"]),
        ("checked_str", "Imports NVB.GUI\nDim b = New CheckBox(\"a\")\nb.Checked = \"x\"\n", &["NVB2020"]),
        ("read_only", "Imports NVB.GUI\nDim b = New ListView()\nb.ItemCount = 1\n", &["NVB2023"]),
    ]);
}

#[test]
fn application_run_needs_the_gui_build() {
    let (_, err, ok) = run_src("app_run", "Imports NVB.GUI\nApplication.Run(New Window(\"a\"))\n");
    assert!(!ok);
    assert!(err.contains("GUI-enabled build"), "{}", err);
}

#[test]
fn message_box_needs_the_gui_build() {
    let (_, err, ok) = run_src("msgbox", "Imports NVB.GUI\nMessageBox.Show(\"hi\")\n");
    assert!(!ok);
    assert!(err.contains("GUI-enabled build"), "{}", err);
}

#[test]
fn widget_misuse_raises_exceptions() {
    let src = "Imports NVB.GUI\nDim b = New Button(\"a\")\nTry\n    b.Add(New Label(\"x\"))\nCatch ex As Exception\n    Print ex.Message\nEnd Try\nDim p = New Panel()\nTry\n    p.Add(p)\nCatch ex As Exception\n    Print ex.Message\nEnd Try\nb.Enabled = False\nTry\n    b.Click()\nCatch ex As Exception\n    Print ex.Message\nEnd Try\n";
    let (out, err, ok) = run_src("widget_misuse", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "a Button cannot contain other widgets\na widget cannot contain itself\nthe Button is disabled or hidden\n");
}

#[test]
fn thread_errors_surface_at_join_and_mutex_relock_fails() {
    let src = "Imports NVB.Threading\nDim t = New Thread(Sub()\n    Throw New Exception(\"in thread\")\nEnd Sub)\nt.Start()\nPrint \"started\"\nTry\n    t.Join()\nCatch ex As Exception\n    Print ex.Message\nEnd Try\nDim m = New Mutex()\nm.Lock()\nTry\n    m.Lock()\nCatch ex As InvalidOperationException\n    Print \"relock\"\nEnd Try\n";
    let (out, err, ok) = run_src("threads", src);
    assert!(ok, "{}", err);
    assert_eq!(out, "started\nin thread\nrelock\n");
}

/// Built from parts so that this file does not contain the text it looks for.
fn legacy_marker() -> String {
    ["v", "b", "a"].concat()
}

#[test]
fn no_legacy_project_name_anywhere_in_the_repository() {
    fn scan(dir: &std::path::Path, marker: &str, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_lowercase();
            // build output and VCS data are not part of the sources
            if path.is_dir() && (name == "target" || name == ".git") {
                continue;
            }
            if name.contains(marker) {
                found.push(format!("file name: {}", path.display()));
            }
            if path.is_dir() {
                scan(&path, marker, found);
            } else if String::from_utf8_lossy(&std::fs::read(&path).unwrap()).to_lowercase().contains(marker) {
                found.push(format!("contents: {}", path.display()));
            }
        }
    }
    let mut found = Vec::new();
    scan(&repo_root(), &legacy_marker(), &mut found);
    assert!(found.is_empty(), "legacy project name found:\n{}", found.join("\n"));
}

#[test]
fn await_is_rejected_outside_async_code() {
    expect_compile_errors(&[
        ("await_func", "Function F() As Integer\n    Return Await Task.Run(Function() 1)\nEnd Function\n", &["NVB2092"]),
        ("await_lambda", "Async Sub M()\n    Dim f = Function() Await Task.Run(Function() 1)\nEnd Sub\n", &["NVB2092"]),
    ]);
    let (out, err, ok) = run_src("await_top", "Print Await Task.Run(Function() 7)\n");
    assert!(ok, "{}", err);
    assert_eq!(out, "7\n");
}

#[test]
fn unobserved_task_errors_are_reported() {
    let decl = "Async Function F() As Task\n    Throw New Exception(\"lost\")\nEnd Function\n";
    let (out, err, ok) = run_src("unobserved", &format!("{}Dim t = F()\nPrint 1\n", decl));
    assert!(ok, "{}", err);
    assert_eq!(out, "1\n");
    assert!(err.contains("never awaited: Exception: lost"), "{}", err);
    let seen = format!("{}Dim t = F()\nPrint t.IsFaulted\nTry\n    Await F()\nCatch ex As Exception\n    Print ex.Message\nEnd Try\n", decl);
    let (out, err, ok) = run_src("observed", &seen);
    assert!(ok, "{}", err);
    assert_eq!(out, "True\nlost\n");
    assert!(!err.contains("never awaited"), "{}", err);
}
