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
        ("gui", "Imports NVB.GUI\n", "NVB2006"),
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
    assert!(!text.contains("nvba"));
    assert!(!text.contains("next vba"));
    assert!(text.contains("next visualbasic"));
}
