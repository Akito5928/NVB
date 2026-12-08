//! NVB.JSON: a mutable JSON object model, parser and serializer.
use crate::value::*;
use std::cell::RefCell;
use std::rc::Rc;

pub type JsonRef = Rc<RefCell<Json>>;

#[derive(Debug, Clone)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(String),
    Arr(Vec<JsonRef>),
    Obj(Vec<(String, JsonRef)>),
}

pub fn jref(j: Json) -> JsonRef {
    Rc::new(RefCell::new(j))
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> P<'a> {
    fn err<T>(&self, msg: &str) -> Result<T, String> {
        let upto = &self.s[..self.i.min(self.s.len())];
        let line = upto.iter().filter(|b| **b == b'\n').count() + 1;
        let col = upto.iter().rev().take_while(|b| **b != b'\n').count() + 1;
        Err(format!("{} at line {}, column {}", msg, line, col))
    }
    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > 200 {
            return self.err("JSON is nested too deeply");
        }
        self.ws();
        match self.s.get(self.i) {
            None => self.err("unexpected end of JSON"),
            Some(b'{') => {
                self.i += 1;
                let mut items = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(Json::Obj(items));
                }
                loop {
                    self.ws();
                    if self.s.get(self.i) != Some(&b'"') {
                        return self.err("expected a string key");
                    }
                    let k = self.string()?;
                    self.ws();
                    if self.s.get(self.i) != Some(&b':') {
                        return self.err("expected ':'");
                    }
                    self.i += 1;
                    let v = self.value(depth + 1)?;
                    items.push((k, jref(v)));
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Json::Obj(items));
                        }
                        _ => return self.err("expected ',' or '}'"),
                    }
                }
            }
            Some(b'[') => {
                self.i += 1;
                let mut items = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(Json::Arr(items));
                }
                loop {
                    let v = self.value(depth + 1)?;
                    items.push(jref(v));
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Json::Arr(items));
                        }
                        _ => return self.err("expected ',' or ']'"),
                    }
                }
            }
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b't') if self.s[self.i..].starts_with(b"true") => {
                self.i += 4;
                Ok(Json::Bool(true))
            }
            Some(b'f') if self.s[self.i..].starts_with(b"false") => {
                self.i += 5;
                Ok(Json::Bool(false))
            }
            Some(b'n') if self.s[self.i..].starts_with(b"null") => {
                self.i += 4;
                Ok(Json::Null)
            }
            Some(c) if *c == b'-' || c.is_ascii_digit() => {
                let st = self.i;
                self.i += 1;
                let mut float = false;
                while self.i < self.s.len() && matches!(self.s[self.i], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-') {
                    if matches!(self.s[self.i], b'.' | b'e' | b'E') {
                        float = true;
                    }
                    self.i += 1;
                }
                let t = std::str::from_utf8(&self.s[st..self.i]).unwrap_or("");
                if !float {
                    if let Ok(v) = t.parse::<i64>() {
                        return Ok(Json::Int(v));
                    }
                }
                match t.parse::<f64>() {
                    Ok(v) => Ok(Json::Num(v)),
                    Err(_) => self.err("invalid number"),
                }
            }
            Some(_) => self.err("unexpected character"),
        }
    }
    fn string(&mut self) -> Result<String, String> {
        self.i += 1; // opening quote
        let mut out: Vec<u8> = Vec::new();
        loop {
            match self.s.get(self.i) {
                None => return self.err("unterminated string"),
                Some(b'"') => {
                    self.i += 1;
                    break;
                }
                Some(b'\\') => {
                    self.i += 1;
                    let c = self.s.get(self.i).copied();
                    self.i += 1;
                    match c {
                        Some(b'"') => out.push(b'"'),
                        Some(b'\\') => out.push(b'\\'),
                        Some(b'/') => out.push(b'/'),
                        Some(b'b') => out.push(8),
                        Some(b'f') => out.push(12),
                        Some(b'n') => out.push(b'\n'),
                        Some(b'r') => out.push(b'\r'),
                        Some(b't') => out.push(b'\t'),
                        Some(b'u') => {
                            let hex = |p: &mut P| -> Option<u32> {
                                let h = std::str::from_utf8(p.s.get(p.i..p.i + 4)?).ok()?;
                                p.i += 4;
                                u32::from_str_radix(h, 16).ok()
                            };
                            let Some(mut cp) = hex(self) else { return self.err("invalid \\u escape") };
                            if (0xD800..0xDC00).contains(&cp) && self.s[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let Some(lo) = hex(self) else { return self.err("invalid \\u escape") };
                                cp = 0x10000 + ((cp - 0xD800) << 10) + (lo.wrapping_sub(0xDC00) & 0x3FF);
                            }
                            let ch = char::from_u32(cp).unwrap_or('\u{FFFD}');
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        _ => return self.err("invalid escape"),
                    }
                }
                Some(b) => {
                    out.push(*b);
                    self.i += 1;
                }
            }
        }
        String::from_utf8(out).or_else(|_| self.err("invalid UTF-8 in string"))
    }
}

pub fn parse(text: &str) -> Result<Json, String> {
    let mut p = P { s: text.as_bytes(), i: 0 };
    let v = p.value(0)?;
    p.ws();
    if p.i != p.s.len() {
        return p.err("unexpected data after the JSON value");
    }
    Ok(v)
}

fn esc(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn to_string(j: &Json, pretty: bool) -> String {
    let mut s = String::new();
    write(j, pretty, 0, &mut s);
    s
}

fn write(j: &Json, pretty: bool, ind: usize, out: &mut String) {
    let nl = |out: &mut String, n: usize| {
        if pretty {
            out.push('\n');
            out.push_str(&"  ".repeat(n));
        }
    };
    match j {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Int(i) => out.push_str(&i.to_string()),
        Json::Num(f) => {
            if f.is_finite() {
                out.push_str(&fmt_double(*f))
            } else {
                out.push_str("null")
            }
        }
        Json::Str(s) => esc(s, out),
        Json::Arr(a) => {
            if a.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                nl(out, ind + 1);
                write(&x.borrow(), pretty, ind + 1, out);
            }
            nl(out, ind);
            out.push(']');
        }
        Json::Obj(o) => {
            if o.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (i, (k, v)) in o.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                nl(out, ind + 1);
                esc(k, out);
                out.push(':');
                if pretty {
                    out.push(' ');
                }
                write(&v.borrow(), pretty, ind + 1, out);
            }
            nl(out, ind);
            out.push('}');
        }
    }
}

/// Convert an NVB value into a JSON tree (Dictionary with String keys, List/Array, primitives).
pub fn from_value(v: &Value, depth: usize) -> Result<JsonRef, RtErr> {
    if depth > 100 {
        return rt("InvalidOperationException", "the value is nested too deeply (or contains a cycle)");
    }
    Ok(match v {
        Value::Nothing => jref(Json::Null),
        Value::Bool(b) => jref(Json::Bool(*b)),
        Value::Int(i) => jref(Json::Int(*i as i64)),
        Value::Long(i) => jref(Json::Int(*i)),
        Value::Double(d) => jref(Json::Num(*d)),
        Value::Char(c) => jref(Json::Str(c.to_string())),
        Value::Str(s) => jref(Json::Str(s.to_string())),
        Value::DateTime(_) | Value::TimeSpan(_) => jref(Json::Str(v.display())),
        Value::Array(a) | Value::List(a) => {
            let mut out = Vec::new();
            for x in a.borrow().iter() {
                out.push(from_value(x, depth + 1)?);
            }
            jref(Json::Arr(out))
        }
        Value::Dict(d) => {
            let mut out = Vec::new();
            for (k, x) in d.borrow().entries.iter() {
                out.push((k.display(), from_value(x, depth + 1)?));
            }
            jref(Json::Obj(out))
        }
        Value::Native(n) => match &*n.borrow() {
            NativeObj::Json(j) => j.clone(),
            _ => return rt("InvalidCastException", "this value cannot be converted to JSON"),
        },
        Value::Obj(o) => {
            // objects serialize as their name only; use a Dictionary for structured data
            jref(Json::Str(o.borrow().name.to_string()))
        }
        _ => return rt("InvalidCastException", "this value cannot be converted to JSON"),
    })
}

/// Convert JSON to plain NVB values: objects -> Dictionary<String, Object>, arrays -> List<Object>.
pub fn to_value(j: &Json) -> Value {
    match j {
        Json::Null => Value::Nothing,
        Json::Bool(b) => Value::Bool(*b),
        Json::Int(i) => i32::try_from(*i).map(Value::Int).unwrap_or(Value::Long(*i)),
        Json::Num(f) => Value::Double(*f),
        Json::Str(s) => Value::str(s),
        Json::Arr(a) => Value::list(a.iter().map(|x| to_value(&x.borrow())).collect()),
        Json::Obj(o) => {
            let mut d = Dict::default();
            for (k, v) in o {
                let _ = d.set(Value::str(k), to_value(&v.borrow()));
            }
            Value::Dict(Rc::new(RefCell::new(d)))
        }
    }
}

fn wrap(j: JsonRef) -> Value {
    Value::Native(Rc::new(RefCell::new(NativeObj::Json(j))))
}

fn arg_json(v: &Value) -> Result<JsonRef, RtErr> {
    from_value(v, 0)
}

pub fn call_static(name: &str, a: &[Value]) -> Result<Value, RtErr> {
    let s = |i: usize| -> Result<String, RtErr> {
        match &a[i] {
            Value::Str(s) => Ok(s.to_string()),
            Value::Nothing => rt("NullReferenceException", "Object reference is Nothing"),
            o => Ok(o.display()),
        }
    };
    Ok(match name {
        "Json.Parse" => match parse(&s(0)?) {
            Ok(j) => wrap(jref(j)),
            Err(e) => return rt("FormatException", format!("invalid JSON: {}", e)),
        },
        "Json.ParseFile" => {
            let path = s(0)?;
            match std::fs::read_to_string(&path) {
                Ok(t) => match parse(&t) {
                    Ok(j) => wrap(jref(j)),
                    Err(e) => return rt("FormatException", format!("invalid JSON in '{}': {}", path, e)),
                },
                Err(e) => return rt("IOException", format!("cannot read '{}': {}", path, e)),
            }
        }
        "Json.NewObject" => wrap(jref(Json::Obj(vec![]))),
        "Json.NewArray" => wrap(jref(Json::Arr(vec![]))),
        "Json.Null" => wrap(jref(Json::Null)),
        "Json.FromString" => wrap(jref(Json::Str(s(0)?))),
        "Json.FromInteger" => wrap(jref(Json::Int(a[0].as_i64().unwrap_or(0)))),
        "Json.FromDouble" => wrap(jref(Json::Num(a[0].as_f64().unwrap_or(0.0)))),
        "Json.FromBoolean" => wrap(jref(Json::Bool(matches!(a[0], Value::Bool(true))))),
        "Json.Serialize" => Value::str(to_string(&arg_json(&a[0])?.borrow(), false)),
        "Json.SerializePretty" => Value::str(to_string(&arg_json(&a[0])?.borrow(), true)),
        "Json.Deserialize" => match parse(&s(0)?) {
            Ok(j) => to_value(&j),
            Err(e) => return rt("FormatException", format!("invalid JSON: {}", e)),
        },
        "Json.WriteFile" => {
            let path = s(0)?;
            let text = to_string(&arg_json(&a[1])?.borrow(), true);
            match std::fs::write(&path, text) {
                Ok(()) => Value::Nothing,
                Err(e) => return rt("IOException", format!("cannot write '{}': {}", path, e)),
            }
        }
        _ => return rt("InvalidOperationException", format!("unknown built-in '{}'", name)),
    })
}

pub fn get_prop(j: &JsonRef, name: &str) -> Result<Value, RtErr> {
    let b = j.borrow();
    Ok(match name {
        "count" => Value::Int(match &*b {
            Json::Arr(a) => a.len() as i32,
            Json::Obj(o) => o.len() as i32,
            Json::Str(s) => s.chars().count() as i32,
            _ => 0,
        }),
        "isnull" => Value::Bool(matches!(*b, Json::Null)),
        "isobject" => Value::Bool(matches!(*b, Json::Obj(_))),
        "isarray" => Value::Bool(matches!(*b, Json::Arr(_))),
        "kind" => Value::str(match &*b {
            Json::Null => "null",
            Json::Bool(_) => "boolean",
            Json::Int(_) | Json::Num(_) => "number",
            Json::Str(_) => "string",
            Json::Arr(_) => "array",
            Json::Obj(_) => "object",
        }),
        _ => return rt("InvalidOperationException", format!("JsonValue has no property '{}'", name)),
    })
}

pub fn call_method(j: &JsonRef, name: &str, a: &[Value]) -> Result<Value, RtErr> {
    let key = |i: usize| a[i].display();
    Ok(match name {
        "get" => match &*j.borrow() {
            Json::Obj(o) => match o.iter().find(|(k, _)| *k == key(0)) {
                Some((_, v)) => wrap(v.clone()),
                None => return rt("KeyNotFoundException", format!("the JSON object has no key '{}'", key(0))),
            },
            _ => return rt("InvalidOperationException", "Get needs a JSON object"),
        },
        "at" => match &*j.borrow() {
            Json::Arr(arr) => {
                let i = a[0].as_i64().unwrap_or(-1);
                if i < 0 || i as usize >= arr.len() {
                    return rt("IndexOutOfRangeException", format!("Index {} was out of range (length {})", i, arr.len()));
                }
                wrap(arr[i as usize].clone())
            }
            _ => return rt("InvalidOperationException", "At needs a JSON array"),
        },
        "has" => match &*j.borrow() {
            Json::Obj(o) => Value::Bool(o.iter().any(|(k, _)| *k == key(0))),
            _ => Value::Bool(false),
        },
        "set" => {
            let v = arg_json(&a[1])?;
            match &mut *j.borrow_mut() {
                Json::Obj(o) => {
                    let k = key(0);
                    match o.iter_mut().find(|(kk, _)| *kk == k) {
                        Some(slot) => slot.1 = v,
                        None => o.push((k, v)),
                    }
                }
                _ => return rt("InvalidOperationException", "Set needs a JSON object"),
            }
            Value::Nothing
        }
        "add" => {
            let v = arg_json(&a[0])?;
            match &mut *j.borrow_mut() {
                Json::Arr(arr) => arr.push(v),
                _ => return rt("InvalidOperationException", "Add needs a JSON array"),
            }
            Value::Nothing
        }
        "remove" => match &mut *j.borrow_mut() {
            Json::Obj(o) => {
                let k = key(0);
                let n = o.len();
                o.retain(|(kk, _)| *kk != k);
                Value::Bool(o.len() != n)
            }
            Json::Arr(arr) => {
                let i = a[0].as_i64().unwrap_or(-1);
                if i >= 0 && (i as usize) < arr.len() {
                    arr.remove(i as usize);
                    Value::Bool(true)
                } else {
                    Value::Bool(false)
                }
            }
            _ => Value::Bool(false),
        },
        "keys" => match &*j.borrow() {
            Json::Obj(o) => Value::list(o.iter().map(|(k, _)| Value::str(k)).collect()),
            _ => Value::list(vec![]),
        },
        "asstring" => match &*j.borrow() {
            Json::Str(s) => Value::str(s),
            Json::Null => return rt("InvalidCastException", "the JSON value is null"),
            other => Value::str(to_string(other, false)),
        },
        "asinteger" | "aslong" => {
            let v = match &*j.borrow() {
                Json::Int(i) => *i,
                Json::Num(f) => *f as i64,
                Json::Str(s) => s.trim().parse::<i64>().map_err(|_| RtErr { kind: "InvalidCastException", message: format!("'{}' is not an integer", s) })?,
                _ => return rt("InvalidCastException", "the JSON value is not a number"),
            };
            if name == "asinteger" {
                match i32::try_from(v) {
                    Ok(i) => Value::Int(i),
                    Err(_) => return rt("OverflowException", "the JSON number does not fit in an Integer"),
                }
            } else {
                Value::Long(v)
            }
        }
        "asdouble" => match &*j.borrow() {
            Json::Int(i) => Value::Double(*i as f64),
            Json::Num(f) => Value::Double(*f),
            Json::Str(s) => Value::Double(s.trim().parse::<f64>().map_err(|_| RtErr { kind: "InvalidCastException", message: format!("'{}' is not a number", s) })?),
            _ => return rt("InvalidCastException", "the JSON value is not a number"),
        },
        "asboolean" => match &*j.borrow() {
            Json::Bool(b) => Value::Bool(*b),
            _ => return rt("InvalidCastException", "the JSON value is not a boolean"),
        },
        "tostring" => Value::str(to_string(&j.borrow(), false)),
        "toprettystring" => Value::str(to_string(&j.borrow(), true)),
        "toobject" => to_value(&j.borrow()),
        _ => return rt("InvalidOperationException", format!("JsonValue has no method '{}'", name)),
    })
}
