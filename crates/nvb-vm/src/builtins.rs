use crate::value::*;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::io::{BufRead, Write};
use std::rc::Rc;

pub const EXCEPTIONS: &[&str] = &[
    "Exception", "ArithmeticException", "DivideByZeroException", "OverflowException", "IndexOutOfRangeException",
    "KeyNotFoundException", "InvalidCastException", "FormatException", "ArgumentException", "IOException",
    "NullReferenceException", "InvalidOperationException", "AssertionException", "NetworkException", "SqlException",
];

pub fn canonical_exc(name: &str) -> &'static str {
    EXCEPTIONS.iter().copied().find(|e| e.eq_ignore_ascii_case(name)).unwrap_or("Exception")
}

pub fn exc_is_a(kind: &str, target: &str) -> bool {
    if target.eq_ignore_ascii_case("Exception") || kind.eq_ignore_ascii_case(target) {
        return true;
    }
    matches!(
        (kind, target.to_lowercase().as_str()),
        ("DivideByZeroException", "arithmeticexception") | ("OverflowException", "arithmeticexception")
    )
}

fn null_ref<T>() -> Result<T, RtErr> {
    rt("NullReferenceException", "Object reference is Nothing")
}

pub fn round_half_even(x: f64) -> f64 {
    let r = x.round();
    if (x - x.trunc()).abs() == 0.5 {
        2.0 * (x / 2.0).round()
    } else {
        r
    }
}

fn str_arg(v: &Value) -> Result<String, RtErr> {
    match v {
        Value::Str(s) => Ok(s.to_string()),
        Value::Nothing => null_ref(),
        o => Ok(o.display()),
    }
}
fn int_arg(v: &Value) -> Result<i64, RtErr> {
    match v.as_i64() {
        Some(i) => Ok(i),
        None => match v.as_f64() {
            Some(f) => Ok(round_half_even(f) as i64),
            None => rt("InvalidCastException", "an integer was expected"),
        },
    }
}
fn f_arg(v: &Value) -> Result<f64, RtErr> {
    v.as_f64().map_or_else(|| rt("InvalidCastException", "a number was expected"), Ok)
}

/// Convert a value to a numeric kind (used by CInt/CLng/... and implicit conversions).
fn overflow_err<T>(what: &str) -> Result<T, RtErr> {
    rt("OverflowException", format!("value is out of range for {}", what))
}

pub fn convert_num(v: &Value, kind: &str) -> Result<Value, RtErr> {
    // normalise the input to either i64 or f64
    enum N {
        I(i64),
        F(f64),
    }
    let n = match v {
        Value::Int(i) => N::I(*i as i64),
        Value::Long(i) => N::I(*i),
        Value::Double(d) => N::F(*d),
        Value::Bool(b) => N::I(if *b { -1 } else { 0 }),
        Value::Char(c) => N::I(*c as i64),
        Value::Str(s) => {
            let t = s.trim();
            if let Ok(i) = t.parse::<i64>() {
                N::I(i)
            } else if let Ok(f) = t.parse::<f64>() {
                N::F(f)
            } else {
                return rt("FormatException", format!("Input string '{}' was not in a correct format", s));
            }
        }
        Value::Nothing => return rt("InvalidCastException", "Nothing cannot be converted to a number"),
        _ => return rt("InvalidCastException", "this value cannot be converted to a number"),
    };
    let as_i = |n: &N, what: &str| -> Result<i64, RtErr> {
        match n {
            N::I(i) => Ok(*i),
            N::F(f) => {
                if f.is_nan() || f.abs() >= 9.2e18 {
                    overflow_err(what)
                } else {
                    Ok(round_half_even(*f) as i64)
                }
            }
        }
    };
    Ok(match kind {
        "byte" => {
            let i = as_i(&n, "Byte")?;
            if !(0..=255).contains(&i) {
                return overflow_err("Byte");
            }
            Value::Int(i as i32)
        }
        "short" => {
            let i = as_i(&n, "Short")?;
            if !(-32768..=32767).contains(&i) {
                return overflow_err("Short");
            }
            Value::Int(i as i32)
        }
        "int" => {
            let i = as_i(&n, "Integer")?;
            if i < i32::MIN as i64 || i > i32::MAX as i64 {
                return overflow_err("Integer");
            }
            Value::Int(i as i32)
        }
        "long" => Value::Long(as_i(&n, "Long")?),
        "single" => Value::Double(match n {
            N::I(i) => i as f32 as f64,
            N::F(f) => f as f32 as f64,
        }),
        _ => Value::Double(match n {
            N::I(i) => i as f64,
            N::F(f) => f,
        }),
    })
}

pub fn get_prop(name: &str, recv: &Value) -> Result<Value, RtErr> {
    if matches!(recv, Value::Nothing) {
        return null_ref();
    }
    Ok(match (recv, name) {
        (Value::Str(s), "length") => Value::Int(s.chars().count() as i32),
        (Value::List(l), "count") | (Value::Array(l), "length") => Value::Int(l.borrow().len() as i32),
        (Value::Dict(d), "count") => Value::Int(d.borrow().entries.len() as i32),
        (Value::Dict(d), "keys") => Value::list(d.borrow().entries.iter().map(|e| e.0.clone()).collect()),
        (Value::Dict(d), "values") => Value::list(d.borrow().entries.iter().map(|e| e.1.clone()).collect()),
        (Value::Exc(e), "message") => Value::str(&e.message),
        (Value::Pair(p), "key") => p.0.clone(),
        (Value::Pair(p), "value") => p.1.clone(),
        _ => return rt("InvalidOperationException", format!("unknown property '{}'", name)),
    })
}

fn idx_check(i: i64, len: usize) -> Result<usize, RtErr> {
    if i < 0 || i as usize >= len {
        rt("IndexOutOfRangeException", format!("Index {} was out of range (length {})", i, len))
    } else {
        Ok(i as usize)
    }
}

pub fn index_get(obj: &Value, idx: &Value) -> Result<Value, RtErr> {
    match obj {
        Value::Array(a) | Value::List(a) => {
            let a = a.borrow();
            let i = idx_check(int_arg(idx)?, a.len())?;
            Ok(a[i].clone())
        }
        Value::Str(s) => {
            let i = int_arg(idx)?;
            let n = s.chars().count();
            let i = idx_check(i, n)?;
            Ok(Value::Char(s.chars().nth(i).unwrap()))
        }
        Value::Dict(d) => match d.borrow().get(idx)? {
            Some(v) => Ok(v),
            None => rt("KeyNotFoundException", format!("The given key '{}' was not present in the dictionary", idx.display())),
        },
        Value::Nothing => null_ref(),
        _ => rt("InvalidOperationException", "this value cannot be indexed"),
    }
}

pub fn index_set(obj: &Value, idx: &Value, v: Value) -> Result<(), RtErr> {
    match obj {
        Value::Array(a) | Value::List(a) => {
            let mut a = a.borrow_mut();
            let i = idx_check(int_arg(idx)?, a.len())?;
            a[i] = v;
            Ok(())
        }
        Value::Dict(d) => d.borrow_mut().set(idx.clone(), v),
        Value::Nothing => null_ref(),
        _ => rt("InvalidOperationException", "this value cannot be assigned by index"),
    }
}

pub fn iter_items(v: &Value) -> Result<Vec<Value>, RtErr> {
    Ok(match v {
        Value::Array(a) | Value::List(a) => a.borrow().clone(),
        Value::Str(s) => s.chars().map(Value::Char).collect(),
        Value::Dict(d) => d.borrow().entries.iter().map(|(k, v)| Value::Pair(Rc::new((k.clone(), v.clone())))).collect(),
        Value::Nothing => return null_ref(),
        _ => return rt("InvalidOperationException", "this value cannot be iterated"),
    })
}

pub fn call_method(name: &str, recv: Value, args: Vec<Value>) -> Result<Value, RtErr> {
    if name == "tostring" {
        return Ok(Value::str(recv.display()));
    }
    match &recv {
        Value::Nothing => null_ref(),
        Value::Str(s) => {
            let s: &str = s;
            Ok(match name {
                "toupper" => Value::str(s.to_uppercase()),
                "tolower" => Value::str(s.to_lowercase()),
                "trim" => Value::str(s.trim()),
                "contains" => Value::Bool(s.contains(&str_arg(&args[0])?)),
                "startswith" => Value::Bool(s.starts_with(&str_arg(&args[0])?)),
                "endswith" => Value::Bool(s.ends_with(&str_arg(&args[0])?)),
                "indexof" => {
                    let pat = str_arg(&args[0])?;
                    match s.find(&pat) {
                        Some(b) => Value::Int(s[..b].chars().count() as i32),
                        None => Value::Int(-1),
                    }
                }
                "replace" => Value::str(s.replace(&str_arg(&args[0])?, &str_arg(&args[1])?)),
                "substring" => {
                    let chars: Vec<char> = s.chars().collect();
                    let start = int_arg(&args[0])?;
                    if start < 0 || start as usize > chars.len() {
                        return rt("ArgumentException", format!("startIndex {} is out of range", start));
                    }
                    let start = start as usize;
                    let len = match args.get(1) {
                        Some(l) => {
                            let l = int_arg(l)?;
                            if l < 0 || start + l as usize > chars.len() {
                                return rt("ArgumentException", format!("length {} is out of range", l));
                            }
                            l as usize
                        }
                        None => chars.len() - start,
                    };
                    Value::str(chars[start..start + len].iter().collect::<String>())
                }
                "split" => {
                    let sep = str_arg(&args[0])?;
                    let parts: Vec<Value> = if sep.is_empty() {
                        vec![Value::str(s)]
                    } else {
                        s.split(sep.as_str()).map(Value::str).collect()
                    };
                    Value::array(parts)
                }
                _ => return rt("InvalidOperationException", format!("unknown method '{}'", name)),
            })
        }
        Value::List(l) => {
            let mut l = l.borrow_mut();
            Ok(match name {
                "add" => {
                    l.push(args[0].clone());
                    Value::Nothing
                }
                "remove" => match l.iter().position(|x| equals(x, &args[0])) {
                    Some(i) => {
                        l.remove(i);
                        Value::Bool(true)
                    }
                    None => Value::Bool(false),
                },
                "removeat" => {
                    let i = idx_check(int_arg(&args[0])?, l.len())?;
                    l.remove(i);
                    Value::Nothing
                }
                "insert" => {
                    let i = int_arg(&args[0])?;
                    if i < 0 || i as usize > l.len() {
                        return rt("IndexOutOfRangeException", format!("Index {} was out of range (length {})", i, l.len()));
                    }
                    l.insert(i as usize, args[1].clone());
                    Value::Nothing
                }
                "contains" => Value::Bool(l.iter().any(|x| equals(x, &args[0]))),
                "indexof" => Value::Int(l.iter().position(|x| equals(x, &args[0])).map_or(-1, |i| i as i32)),
                "clear" => {
                    l.clear();
                    Value::Nothing
                }
                "reverse" => {
                    l.reverse();
                    Value::Nothing
                }
                "sort" => {
                    let mut bad = false;
                    l.sort_by(|a, b| {
                        compare(a, b).unwrap_or_else(|| {
                            bad = true;
                            Ordering::Equal
                        })
                    });
                    if bad {
                        return rt("InvalidOperationException", "the list contains values that cannot be compared");
                    }
                    Value::Nothing
                }
                "toarray" => Value::array(l.clone()),
                "setadd" => {
                    if l.iter().any(|x| equals(x, &args[0])) {
                        Value::Bool(false)
                    } else {
                        l.push(args[0].clone());
                        Value::Bool(true)
                    }
                }
                "dequeue" => {
                    if l.is_empty() {
                        return rt("InvalidOperationException", "the Queue is empty");
                    }
                    l.remove(0)
                }
                "peek" => match l.first() {
                    Some(v) => v.clone(),
                    None => return rt("InvalidOperationException", "the Queue is empty"),
                },
                "peeklast" => match l.last() {
                    Some(v) => v.clone(),
                    None => return rt("InvalidOperationException", "the Stack is empty"),
                },
                "pop" => match l.pop() {
                    Some(v) => v,
                    None => return rt("InvalidOperationException", "the Stack is empty"),
                },
                "union" | "intersect" | "except" => {
                    let other = iter_items(&args[0])?;
                    let mut out: Vec<Value> = Vec::new();
                    let keep = |x: &Value| -> bool {
                        match name {
                            "intersect" => other.iter().any(|o| equals(o, x)),
                            "except" => !other.iter().any(|o| equals(o, x)),
                            _ => true,
                        }
                    };
                    for x in l.iter() {
                        if keep(x) && !out.iter().any(|o| equals(o, x)) {
                            out.push(x.clone());
                        }
                    }
                    if name == "union" {
                        for x in other.iter() {
                            if !out.iter().any(|o| equals(o, x)) {
                                out.push(x.clone());
                            }
                        }
                    }
                    Value::list(out)
                }
                _ => return rt("InvalidOperationException", format!("unknown method '{}'", name)),
            })
        }
        Value::Array(a) => {
            let a = a.borrow();
            Ok(match name {
                "contains" => Value::Bool(a.iter().any(|x| equals(x, &args[0]))),
                "indexof" => Value::Int(a.iter().position(|x| equals(x, &args[0])).map_or(-1, |i| i as i32)),
                _ => return rt("InvalidOperationException", format!("unknown method '{}'", name)),
            })
        }
        Value::Dict(d) => Ok(match name {
            "containskey" => Value::Bool(d.borrow().get(&args[0])?.is_some()),
            "remove" => Value::Bool(d.borrow_mut().remove(&args[0])?),
            "clear" => {
                let mut d = d.borrow_mut();
                d.map.clear();
                d.entries.clear();
                Value::Nothing
            }
            _ => return rt("InvalidOperationException", format!("unknown method '{}'", name)),
        }),
        _ => rt("InvalidOperationException", format!("unknown method '{}'", name)),
    }
}

pub fn new_obj(name: &str, args: Vec<Value>) -> Result<Value, RtErr> {
    if let Some(kind) = name.strip_prefix("native:") {
        return match kind {
            "Bitmap" => crate::graphics::create(args[0].as_i64().unwrap_or(0), args[1].as_i64().unwrap_or(0)),
            "Thread" | "Mutex" | "AtomicInteger" => crate::threading::construct(kind, &args),
            _ => crate::gui::new_widget(kind, &args),
        };
    }
    if let Some(kind) = name.strip_prefix("exception:") {
        let kind = canonical_exc(kind);
        let msg = match args.first() {
            Some(m) => m.display(),
            None => format!("Exception of type '{}' was thrown.", kind),
        };
        return Ok(Value::exc(kind, msg));
    }
    match name {
        "list" => Ok(Value::list(vec![])),
        "dictionary" => Ok(Value::Dict(Rc::new(RefCell::new(Dict::default())))),
        "array" => {
            let n = int_arg(&args[1])?;
            if n < 0 {
                return rt("ArgumentException", "an array length cannot be negative");
            }
            Ok(Value::array(vec![args[0].clone(); n as usize]))
        }
        _ => rt("InvalidOperationException", format!("cannot create '{}'", name)),
    }
}

fn io_err<T>(e: std::io::Error, what: &str) -> Result<T, RtErr> {
    rt("IOException", format!("{}: {}", what, e))
}

fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

fn read_line(out: &mut dyn Write) -> Option<String> {
    let _ = out.flush();
    let mut s = String::new();
    match std::io::stdin().lock().read_line(&mut s) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(s.trim_end_matches(['\r', '\n']).to_string()),
    }
}

pub fn call_builtin(name: &str, a: Vec<Value>, out: &mut dyn Write) -> Result<Value, RtErr> {
    if name.starts_with("Json.") {
        return crate::json::call_static(name, &a);
    }
    if name.starts_with("DateTime.") || name.starts_with("TimeSpan.") {
        return crate::datetime::call_static(name, &a);
    }
    if name.starts_with("Http.") || name.starts_with("Dns.") || name.starts_with("Tcp.") || name.starts_with("Udp.") {
        return crate::net::call_static(name, &a);
    }
    if name.starts_with("Color.") || name.starts_with("Bitmap.") {
        return crate::graphics::call_static(name, &a);
    }
    if name == "Thread.Sleep" {
        std::thread::sleep(std::time::Duration::from_millis(a[0].as_i64().unwrap_or(0).max(0) as u64));
        return Ok(Value::Nothing);
    }
    if name == "MessageBox.Show" {
        if crate::gui::backend().is_none() {
            return rt("InvalidOperationException", "this build of nvb cannot show message boxes: use the GUI-enabled build (see docs/gui.md)");
        }
        crate::gui::push_message(a.get(1).map(|t| t.display()).unwrap_or_default(), a[0].display());
        return Ok(Value::Nothing);
    }
    if name.starts_with("Hash.") || name.starts_with("Crypto.") {
        return crate::security::call_static(name, &a);
    }
    if name == "Db.Open" {
        return crate::data::open(&a[0].display());
    }
    if name.starts_with("Web.") || name.starts_with("WebServer.") {
        return crate::web::call_static(name, &a);
    }
    let s = |i: usize| str_arg(&a[i]);
    Ok(match name {
        // ---- VB-style functions
        "Len" => Value::Int(s(0)?.chars().count() as i32),
        "Left" | "Right" => {
            let t: Vec<char> = s(0)?.chars().collect();
            let n = int_arg(&a[1])?;
            if n < 0 {
                return rt("ArgumentException", "length cannot be negative");
            }
            let n = (n as usize).min(t.len());
            if name == "Left" { Value::str(t[..n].iter().collect::<String>()) } else { Value::str(t[t.len() - n..].iter().collect::<String>()) }
        }
        "Mid" => {
            let t: Vec<char> = s(0)?.chars().collect();
            let start = int_arg(&a[1])?;
            if start < 1 {
                return rt("ArgumentException", "Mid start is 1-based and must be >= 1");
            }
            let start = (start as usize - 1).min(t.len());
            let len = match a.get(2) {
                Some(l) => int_arg(l)?.max(0) as usize,
                None => t.len(),
            };
            let end = (start + len).min(t.len());
            Value::str(t[start..end].iter().collect::<String>())
        }
        "UCase" => Value::str(s(0)?.to_uppercase()),
        "LCase" => Value::str(s(0)?.to_lowercase()),
        "Trim" => Value::str(s(0)?.trim()),
        "Chr" => {
            let c = int_arg(&a[0])?;
            match u32::try_from(c).ok().and_then(char::from_u32) {
                Some(c) => Value::str(c.to_string()),
                None => return rt("ArgumentException", "invalid character code"),
            }
        }
        "Asc" => match s(0)?.chars().next() {
            Some(c) => Value::Int(c as i32),
            None => return rt("ArgumentException", "Asc needs a non-empty string"),
        },
        "CInt" => convert_num(&a[0], "int")?,
        "CLng" => convert_num(&a[0], "long")?,
        "CDbl" => convert_num(&a[0], "double")?,
        "CSng" => convert_num(&a[0], "single")?,
        "CByte" => convert_num(&a[0], "byte")?,
        "CShort" => convert_num(&a[0], "short")?,
        "CStr" => Value::str(a[0].display()),
        "CBool" => match &a[0] {
            Value::Bool(b) => Value::Bool(*b),
            Value::Str(t) => match t.trim().to_lowercase().as_str() {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                _ => return rt("FormatException", format!("'{}' is not a valid Boolean", t)),
            },
            Value::Nothing => return rt("InvalidCastException", "Nothing cannot be converted to Boolean"),
            other => Value::Bool(f_arg(other)? != 0.0),
        },
        "IsNumeric" => Value::Bool(s(0)?.trim().parse::<f64>().is_ok()),
        "Input" => {
            if let Some(p) = a.first() {
                let _ = write!(out, "{}", p.display());
            }
            Value::str(read_line(out).unwrap_or_default())
        }
        // ---- Math
        "Math.PI" => Value::Double(std::f64::consts::PI),
        "Math.E" => Value::Double(std::f64::consts::E),
        "Math.Abs" => match &a[0] {
            Value::Int(i) => match i.checked_abs() {
                Some(v) => Value::Int(v),
                None => return rt("OverflowException", "Math.Abs overflow"),
            },
            Value::Long(i) => match i.checked_abs() {
                Some(v) => Value::Long(v),
                None => return rt("OverflowException", "Math.Abs overflow"),
            },
            v => Value::Double(f_arg(v)?.abs()),
        },
        "Math.Max" | "Math.Min" => {
            let want_max = name == "Math.Max";
            if matches!(a[0], Value::Double(_)) || matches!(a[1], Value::Double(_)) {
                let (x, y) = (f_arg(&a[0])?, f_arg(&a[1])?);
                Value::Double(if want_max { x.max(y) } else { x.min(y) })
            } else {
                let (x, y) = (int_arg(&a[0])?, int_arg(&a[1])?);
                let r = if want_max { x.max(y) } else { x.min(y) };
                if matches!(a[0], Value::Long(_)) || matches!(a[1], Value::Long(_)) { Value::Long(r) } else { Value::Int(r as i32) }
            }
        }
        "Math.Sign" => {
            let f = f_arg(&a[0])?;
            Value::Int(if f > 0.0 { 1 } else if f < 0.0 { -1 } else { 0 })
        }
        "Math.Sqrt" => Value::Double(f_arg(&a[0])?.sqrt()),
        "Math.Pow" => Value::Double(f_arg(&a[0])?.powf(f_arg(&a[1])?)),
        "Math.Floor" => Value::Double(f_arg(&a[0])?.floor()),
        "Math.Ceiling" => Value::Double(f_arg(&a[0])?.ceil()),
        "Math.Truncate" => Value::Double(f_arg(&a[0])?.trunc()),
        "Math.Round" => {
            let x = f_arg(&a[0])?;
            let d = match a.get(1) {
                Some(d) => int_arg(d)?.clamp(0, 15) as i32,
                None => 0,
            };
            let m = 10f64.powi(d);
            Value::Double(round_half_even(x * m) / m)
        }
        "Math.Sin" => Value::Double(f_arg(&a[0])?.sin()),
        "Math.Cos" => Value::Double(f_arg(&a[0])?.cos()),
        "Math.Tan" => Value::Double(f_arg(&a[0])?.tan()),
        "Math.Atan" => Value::Double(f_arg(&a[0])?.atan()),
        "Math.Atan2" => Value::Double(f_arg(&a[0])?.atan2(f_arg(&a[1])?)),
        "Math.Log" => Value::Double(f_arg(&a[0])?.ln()),
        "Math.Log10" => Value::Double(f_arg(&a[0])?.log10()),
        "Math.Exp" => Value::Double(f_arg(&a[0])?.exp()),
        // ---- numeric statics / parsing
        "Integer.MaxValue" => Value::Int(i32::MAX),
        "Integer.MinValue" => Value::Int(i32::MIN),
        "Long.MaxValue" => Value::Long(i64::MAX),
        "Long.MinValue" => Value::Long(i64::MIN),
        "Double.MaxValue" => Value::Double(f64::MAX),
        "Double.MinValue" => Value::Double(f64::MIN),
        "Integer.Parse" | "Long.Parse" => {
            let t = s(0)?;
            match t.trim().parse::<i64>() {
                Ok(v) if name == "Long.Parse" => Value::Long(v),
                Ok(v) => match i32::try_from(v) {
                    Ok(i) => Value::Int(i),
                    Err(_) => return rt("OverflowException", format!("'{}' is out of range for Integer", t)),
                },
                Err(_) => return rt("FormatException", format!("Input string '{}' was not in a correct format", t)),
            }
        }
        "Double.Parse" => {
            let t = s(0)?;
            match t.trim().parse::<f64>() {
                Ok(v) => Value::Double(v),
                Err(_) => return rt("FormatException", format!("Input string '{}' was not in a correct format", t)),
            }
        }
        "Boolean.Parse" => match s(0)?.trim().to_lowercase().as_str() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            t => return rt("FormatException", format!("'{}' is not a valid Boolean", t)),
        },
        // ---- String
        "String.Empty" => Value::str(""),
        "String.IsNullOrEmpty" => Value::Bool(match &a[0] {
            Value::Nothing => true,
            Value::Str(t) => t.is_empty(),
            _ => false,
        }),
        "String.Join" => {
            let sep = s(0)?;
            let items = iter_items(&a[1])?;
            Value::str(items.iter().map(|v| v.display()).collect::<Vec<_>>().join(&sep))
        }
        // ---- IO
        "File.ReadAllText" => match std::fs::read_to_string(s(0)?) {
            Ok(t) => Value::str(t),
            Err(e) => return io_err(e, &format!("cannot read '{}'", s(0)?)),
        },
        "File.WriteAllText" => match std::fs::write(s(0)?, s(1)?) {
            Ok(()) => Value::Nothing,
            Err(e) => return io_err(e, &format!("cannot write '{}'", s(0)?)),
        },
        "File.AppendAllText" => {
            use std::fs::OpenOptions;
            let (p, t) = (s(0)?, s(1)?);
            let r = OpenOptions::new().create(true).append(true).open(p).and_then(|mut f| f.write_all(t.as_bytes()));
            match r {
                Ok(()) => Value::Nothing,
                Err(e) => return io_err(e, &format!("cannot append to '{}'", s(0)?)),
            }
        }
        "File.Exists" => Value::Bool(std::path::Path::new(&s(0)?).is_file()),
        "File.Delete" => match std::fs::remove_file(s(0)?) {
            Ok(()) => Value::Nothing,
            Err(e) => return io_err(e, &format!("cannot delete '{}'", s(0)?)),
        },
        "File.ReadAllLines" => match std::fs::read_to_string(s(0)?) {
            Ok(t) => Value::array(t.lines().map(Value::str).collect()),
            Err(e) => return io_err(e, &format!("cannot read '{}'", s(0)?)),
        },
        "File.WriteAllLines" => {
            let items = iter_items(&a[1])?;
            let mut text = items.iter().map(|v| v.display()).collect::<Vec<_>>().join("\n");
            text.push('\n');
            match std::fs::write(s(0)?, text) {
                Ok(()) => Value::Nothing,
                Err(e) => return io_err(e, &format!("cannot write '{}'", s(0)?)),
            }
        }
        "Directory.Exists" => Value::Bool(std::path::Path::new(&s(0)?).is_dir()),
        "Directory.CreateDirectory" => match std::fs::create_dir_all(s(0)?) {
            Ok(()) => Value::Nothing,
            Err(e) => return io_err(e, &format!("cannot create '{}'", s(0)?)),
        },
        "Directory.GetFiles" => match std::fs::read_dir(s(0)?) {
            Ok(rd) => {
                let mut v: Vec<String> = rd.filter_map(|e| e.ok()).filter(|e| e.path().is_file()).map(|e| e.path().to_string_lossy().to_string()).collect();
                v.sort();
                Value::array(v.into_iter().map(Value::str).collect())
            }
            Err(e) => return io_err(e, &format!("cannot list '{}'", s(0)?)),
        },
        "Path.Combine" => Value::str(std::path::Path::new(&s(0)?).join(s(1)?).to_string_lossy().to_string()),
        "Path.GetFileName" => Value::str(std::path::Path::new(&s(0)?).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()),
        "Path.GetExtension" => Value::str(std::path::Path::new(&s(0)?).extension().map(|f| format!(".{}", f.to_string_lossy())).unwrap_or_default()),
        "Path.GetTempPath" => Value::str(std::env::temp_dir().to_string_lossy().to_string()),
        "Path.GetDirectoryName" => Value::str(std::path::Path::new(&s(0)?).parent().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()),
        // ---- System
        "Environment.NewLine" => Value::str("\n"),
        "Environment.OSName" => Value::str(os_name()),
        "Environment.CurrentDirectory" => Value::str(std::env::current_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()),
        "Environment.GetVariable" => match std::env::var(s(0)?) {
            Ok(v) => Value::str(v),
            Err(_) => Value::Nothing,
        },
        // ---- Console
        "Console.ReadLine" => match read_line(out) {
            Some(l) => Value::str(l),
            None => Value::Nothing,
        },
        "Console.Write" => {
            let _ = write!(out, "{}", a[0].display());
            Value::Nothing
        }
        "Console.WriteLine" => {
            let _ = writeln!(out, "{}", a.first().map(|v| v.display()).unwrap_or_default());
            Value::Nothing
        }
        // ---- Testing
        "Assert.True" | "Assert.False" => {
            let want = name == "Assert.True";
            match &a[0] {
                Value::Bool(b) if *b == want => Value::Nothing,
                _ => {
                    let msg = a.get(1).map(|m| m.display()).unwrap_or_else(|| format!("{} failed", name));
                    return rt("AssertionException", msg);
                }
            }
        }
        "Assert.Equal" | "Assert.NotEqual" => {
            let want_eq = name == "Assert.Equal";
            if equals(&a[0], &a[1]) == want_eq {
                Value::Nothing
            } else {
                let detail = if want_eq {
                    format!("{} failed: expected <{}> but was <{}>", name, a[0].display(), a[1].display())
                } else {
                    format!("{} failed: both values are <{}>", name, a[0].display())
                };
                let msg = match a.get(2) {
                    Some(m) => format!("{} ({})", m.display(), detail),
                    None => detail,
                };
                return rt("AssertionException", msg);
            }
        }
        "Assert.Fail" => return rt("AssertionException", s(0)?),
        _ => return rt("InvalidOperationException", format!("unknown built-in '{}'", name)),
    })
}
