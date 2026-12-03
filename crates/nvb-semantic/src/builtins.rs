//! Signatures of built-in functions, classes and members.
use nvb_syntax::Ty;

pub const KNOWN_EXCEPTIONS: &[&str] = &[
    "Exception",
    "ArithmeticException",
    "DivideByZeroException",
    "OverflowException",
    "IndexOutOfRangeException",
    "KeyNotFoundException",
    "InvalidCastException",
    "FormatException",
    "ArgumentException",
    "IOException",
    "NullReferenceException",
    "InvalidOperationException",
    "AssertionException",
];

/// Namespaces named by the specification that have no implementation yet.
pub const UNIMPLEMENTED_NAMESPACES: &[&str] = &[
    "nvb.json", "nvb.net", "nvb.gui", "nvb.graphics", "nvb.data", "nvb.web", "nvb.threading",
    "nvb.security",
];

pub const IMPLEMENTED_NAMESPACES: &[&str] =
    &["nvb", "nvb.core", "nvb.io", "nvb.collections", "nvb.system", "nvb.testing"];

/// (full name, params, return). Params: comma separated, `=` suffix marks optional,
/// `|` separates alternatives, `Num` is any numeric type. Return `=Num` is the promoted numeric type.
pub const BUILTINS: &[(&str, &str, &str)] = &[
    // global functions
    ("Len", "String", "Integer"),
    ("Left", "String,Integer", "String"),
    ("Right", "String,Integer", "String"),
    ("Mid", "String,Integer,Integer=", "String"),
    ("UCase", "String", "String"),
    ("LCase", "String", "String"),
    ("Trim", "String", "String"),
    ("Chr", "Integer", "String"),
    ("Asc", "String", "Integer"),
    ("CInt", "Object", "Integer"),
    ("CLng", "Object", "Long"),
    ("CDbl", "Object", "Double"),
    ("CSng", "Object", "Single"),
    ("CStr", "Object", "String"),
    ("CBool", "Object", "Boolean"),
    ("CByte", "Object", "Byte"),
    ("CShort", "Object", "Short"),
    ("IsNumeric", "String", "Boolean"),
    ("Input", "String=", "String"),
    // Math
    ("Math.Abs", "Num", "=Num"),
    ("Math.Max", "Num,Num", "=Num"),
    ("Math.Min", "Num,Num", "=Num"),
    ("Math.Sign", "Num", "Integer"),
    ("Math.Sqrt", "Double", "Double"),
    ("Math.Pow", "Double,Double", "Double"),
    ("Math.Floor", "Double", "Double"),
    ("Math.Ceiling", "Double", "Double"),
    ("Math.Round", "Double,Integer=", "Double"),
    ("Math.Truncate", "Double", "Double"),
    ("Math.Sin", "Double", "Double"),
    ("Math.Cos", "Double", "Double"),
    ("Math.Tan", "Double", "Double"),
    ("Math.Atan", "Double", "Double"),
    ("Math.Atan2", "Double,Double", "Double"),
    ("Math.Log", "Double", "Double"),
    ("Math.Log10", "Double", "Double"),
    ("Math.Exp", "Double", "Double"),
    // String
    ("String.IsNullOrEmpty", "String?", "Boolean"),
    ("String.Join", "String,Array<String>|List<String>", "String"),
    // Parse
    ("Integer.Parse", "String", "Integer"),
    ("Long.Parse", "String", "Long"),
    ("Double.Parse", "String", "Double"),
    ("Boolean.Parse", "String", "Boolean"),
    // NVB.IO
    ("File.ReadAllText", "String", "String"),
    ("File.WriteAllText", "String,String", "Unit"),
    ("File.AppendAllText", "String,String", "Unit"),
    ("File.Exists", "String", "Boolean"),
    ("File.Delete", "String", "Unit"),
    ("File.ReadAllLines", "String", "Array<String>"),
    ("File.WriteAllLines", "String,Array<String>|List<String>", "Unit"),
    ("Directory.Exists", "String", "Boolean"),
    ("Directory.CreateDirectory", "String", "Unit"),
    ("Directory.GetFiles", "String", "Array<String>"),
    ("Path.Combine", "String,String", "String"),
    ("Path.GetFileName", "String", "String"),
    ("Path.GetExtension", "String", "String"),
    ("Path.GetDirectoryName", "String", "String"),
    // NVB.System
    ("Environment.GetVariable", "String", "String?"),
    // Console
    ("Console.ReadLine", "", "String?"),
    ("Console.Write", "Object", "Unit"),
    ("Console.WriteLine", "Object=", "Unit"),
    // NVB.Testing
    ("Assert.True", "Boolean,String=", "Unit"),
    ("Assert.False", "Boolean,String=", "Unit"),
    ("Assert.Equal", "Object,Object,String=", "Unit"),
    ("Assert.NotEqual", "Object,Object,String=", "Unit"),
    ("Assert.Fail", "String", "Unit"),
];

/// Static properties: (class.name, type)
pub const STATIC_PROPS: &[(&str, &str)] = &[
    ("Math.PI", "Double"),
    ("Math.E", "Double"),
    ("Integer.MaxValue", "Integer"),
    ("Integer.MinValue", "Integer"),
    ("Long.MaxValue", "Long"),
    ("Long.MinValue", "Long"),
    ("Double.MaxValue", "Double"),
    ("Double.MinValue", "Double"),
    ("String.Empty", "String"),
    ("Environment.NewLine", "String"),
    ("Environment.OSName", "String"),
    ("Environment.CurrentDirectory", "String"),
];

pub const CLASSES: &[&str] = &[
    "Math", "String", "Integer", "Long", "Double", "Boolean", "File", "Directory", "Path", "Environment",
    "Console", "Assert",
];

/// Import required to use a class (lowercase namespace), if any.
pub fn class_import(class: &str) -> Option<&'static str> {
    match class {
        "File" | "Directory" | "Path" => Some("nvb.io"),
        "Environment" => Some("nvb.system"),
        "Assert" => Some("nvb.testing"),
        _ => None,
    }
}

pub fn canonical_class(name: &str) -> Option<&'static str> {
    CLASSES.iter().copied().find(|c| c.eq_ignore_ascii_case(name))
}

pub fn parse_ty(s: &str) -> Ty {
    match s {
        "Integer" => Ty::Integer,
        "Long" => Ty::Long,
        "Double" => Ty::Double,
        "String" => Ty::String,
        "Boolean" => Ty::Boolean,
        "Char" => Ty::Char,
        "Object" => Ty::Object,
        "Unit" => Ty::Unit,
        "Byte" => Ty::Byte,
        "Short" => Ty::Short,
        "Single" => Ty::Single,
        "String?" => Ty::Nullable(Box::new(Ty::String)),
        "Array<String>" => Ty::Array(Box::new(Ty::String)),
        "List<String>" => Ty::List(Box::new(Ty::String)),
        other => panic!("bad builtin type {}", other),
    }
}

#[derive(Debug, Clone)]
pub struct BParam {
    pub alts: Vec<Ty>,
    pub optional: bool,
    pub num: bool,
}

#[derive(Debug, Clone)]
pub struct BSig {
    pub name: &'static str,
    pub params: Vec<BParam>,
    pub ret: Ty,
    pub ret_num: bool,
}

pub fn builtin_sig(full_name: &str) -> Option<BSig> {
    let (name, params, ret) = BUILTINS.iter().find(|(n, _, _)| n.eq_ignore_ascii_case(full_name))?;
    let mut ps = Vec::new();
    for p in params.split(',').filter(|p| !p.is_empty()) {
        let (p, optional) = match p.strip_suffix('=') {
            Some(x) => (x, true),
            None => (p, false),
        };
        if p == "Num" {
            ps.push(BParam { alts: vec![], optional, num: true });
        } else {
            ps.push(BParam { alts: p.split('|').map(parse_ty).collect(), optional, num: false });
        }
    }
    let (ret_ty, ret_num) = if *ret == "=Num" { (Ty::Unknown, true) } else { (parse_ty(ret), false) };
    Some(BSig { name, params: ps, ret: ret_ty, ret_num })
}

pub fn static_prop(full_name: &str) -> Option<(&'static str, Ty)> {
    STATIC_PROPS
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(full_name))
        .map(|(n, t)| (*n, parse_ty(t)))
}

pub struct MethodSig {
    pub params: Vec<Ty>,
    pub min: usize,
    pub ret: Ty,
    /// runtime method name when it differs from the source name
    pub rt: Option<&'static str>,
}

fn m(params: Vec<Ty>, min: usize, ret: Ty) -> Option<MethodSig> {
    Some(MethodSig { params, min, ret, rt: None })
}

fn mr(params: Vec<Ty>, min: usize, ret: Ty, rt: &'static str) -> Option<MethodSig> {
    Some(MethodSig { params, min, ret, rt: Some(rt) })
}

/// Instance method signature for `recv.name(...)`. `name` is lowercase.
pub fn method_sig(recv: &Ty, name: &str) -> Option<MethodSig> {
    use Ty::*;
    if name == "tostring" {
        return match recv {
            Unit => None,
            _ => m(vec![], 0, String),
        };
    }
    match recv {
        String => match name {
            "toupper" | "tolower" | "trim" => m(vec![], 0, String),
            "contains" | "startswith" | "endswith" => m(vec![String], 1, Boolean),
            "indexof" => m(vec![String], 1, Integer),
            "replace" => m(vec![String, String], 2, String),
            "substring" => m(vec![Integer, Integer], 1, String),
            "split" => m(vec![String], 1, Array(Box::new(String))),
            _ => None,
        },
        List(t) => {
            let t = (**t).clone();
            match name {
                "add" => m(vec![t], 1, Unit),
                "remove" => m(vec![t], 1, Boolean),
                "removeat" => m(vec![Integer], 1, Unit),
                "insert" => m(vec![Integer, t], 2, Unit),
                "contains" => m(vec![t], 1, Boolean),
                "indexof" => m(vec![t], 1, Integer),
                "clear" | "sort" | "reverse" => m(vec![], 0, Unit),
                "toarray" => m(vec![], 0, Array(Box::new(t))),
                "foreach" => m(vec![Func(vec![t], Box::new(Unit))], 1, Unit),
                "where" => m(vec![Func(vec![t.clone()], Box::new(Boolean))], 1, List(Box::new(t))),
                "select" => m(vec![Func(vec![t], Box::new(Unknown))], 1, List(Box::new(Unknown))),
                "any" | "all" => m(vec![Func(vec![t], Box::new(Boolean))], 1, Boolean),
                _ => None,
            }
        }
        Set(t) => {
            let t = (**t).clone();
            let s = Set(Box::new(t.clone()));
            match name {
                "add" => mr(vec![t], 1, Boolean, "setadd"),
                "remove" => m(vec![t], 1, Boolean),
                "contains" => m(vec![t], 1, Boolean),
                "clear" => m(vec![], 0, Unit),
                "union" | "intersect" | "except" => {
                    let rtn = match name {
                        "union" => "union",
                        "intersect" => "intersect",
                        _ => "except",
                    };
                    mr(vec![s.clone()], 1, s, rtn)
                }
                _ => None,
            }
        }
        Queue(t) => {
            let t = (**t).clone();
            match name {
                "enqueue" => mr(vec![t], 1, Unit, "add"),
                "dequeue" => m(vec![], 0, t),
                "peek" => m(vec![], 0, t),
                "contains" => m(vec![t], 1, Boolean),
                "clear" => m(vec![], 0, Unit),
                _ => None,
            }
        }
        Stack(t) => {
            let t = (**t).clone();
            match name {
                "push" => mr(vec![t], 1, Unit, "add"),
                "pop" => m(vec![], 0, t),
                "peek" => mr(vec![], 0, t, "peeklast"),
                "contains" => m(vec![t], 1, Boolean),
                "clear" => m(vec![], 0, Unit),
                _ => None,
            }
        }
        Array(t) => {
            let t = (**t).clone();
            match name {
                "contains" => m(vec![t], 1, Boolean),
                "indexof" => m(vec![t], 1, Integer),
                "foreach" => m(vec![Func(vec![t], Box::new(Unit))], 1, Unit),
                "where" => m(vec![Func(vec![t.clone()], Box::new(Boolean))], 1, List(Box::new(t))),
                "select" => m(vec![Func(vec![t], Box::new(Unknown))], 1, List(Box::new(Unknown))),
                "any" | "all" => m(vec![Func(vec![t], Box::new(Boolean))], 1, Boolean),
                _ => None,
            }
        }
        Dict(k, _) => {
            let k = (**k).clone();
            match name {
                "containskey" => m(vec![k], 1, Boolean),
                "remove" => m(vec![k], 1, Boolean),
                "clear" => m(vec![], 0, Unit),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Instance property type for `recv.name`. `name` is lowercase.
pub fn prop_sig(recv: &Ty, name: &str) -> Option<Ty> {
    use Ty::*;
    match (recv, name) {
        (String, "length") => Some(Integer),
        (List(_), "count") => Some(Integer),
        (Array(_), "length") => Some(Integer),
        (Set(_), "count") | (Queue(_), "count") | (Stack(_), "count") => Some(Integer),
        (Dict(..), "count") => Some(Integer),
        (Dict(k, _), "keys") => Some(List(k.clone())),
        (Dict(_, v), "values") => Some(List(v.clone())),
        (Exception, "message") => Some(String),
        (Pair(k, _), "key") => Some((**k).clone()),
        (Pair(_, v), "value") => Some((**v).clone()),
        _ => None,
    }
}
