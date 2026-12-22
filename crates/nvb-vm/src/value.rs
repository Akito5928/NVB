use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug)]
pub struct Exc {
    pub kind: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    I(i64),
    S(String),
    B(bool),
    C(char),
}

#[derive(Debug, Default)]
pub struct Dict {
    pub map: HashMap<Key, usize>,
    pub entries: Vec<(Value, Value)>,
}

#[derive(Debug)]
pub struct IterState {
    pub items: Vec<Value>,
    pub idx: usize,
}

#[derive(Debug)]
pub struct Object {
    pub class: usize,
    pub name: Rc<str>,
    pub fields: Vec<Value>,
}

#[derive(Debug)]
pub struct Closure {
    pub func: usize,
    pub caps: Vec<Rc<RefCell<Value>>>,
}

#[derive(Debug, Clone)]
pub enum Value {
    Nothing,
    Bool(bool),
    Int(i32),
    Long(i64),
    Double(f64),
    Char(char),
    Str(Rc<str>),
    Array(Rc<RefCell<Vec<Value>>>),
    List(Rc<RefCell<Vec<Value>>>),
    Dict(Rc<RefCell<Dict>>),
    Exc(Rc<Exc>),
    Pair(Rc<(Value, Value)>),
    Iter(Rc<RefCell<IterState>>),
    Obj(Rc<RefCell<Object>>),
    Cell(Rc<RefCell<Value>>),
    Closure(Rc<Closure>),
    /// microseconds since 1970-01-01 (wall-clock time)
    DateTime(i64),
    /// microseconds
    TimeSpan(i64),
    Native(Rc<RefCell<NativeObj>>),
}

/// Objects implemented by the runtime library (JSON, HTTP, databases, sockets, servers).
#[derive(Debug)]
pub enum NativeObj {
    Json(crate::json::JsonRef),
    Http(crate::net::HttpResp),
    Db(crate::data::Database),
    Reader(crate::data::Reader),
    Tcp(crate::net::TcpConn),
    TcpServer(std::net::TcpListener),
    Udp(std::net::UdpSocket),
    Server(Rc<crate::web::ServerState>),
    Request(Rc<crate::web::Request>),
    Bitmap(crate::graphics::BitmapRef),
    Widget(crate::gui::WidgetRef),
    Task(crate::threading::TaskData),
    Thread(crate::threading::ThreadData),
    Mutex(bool),
    Atomic(i64),
}

/// Runtime error that becomes an NVB exception.
#[derive(Debug, Clone)]
pub struct RtErr {
    pub kind: &'static str,
    pub message: String,
}

pub fn rt<T>(kind: &'static str, message: impl Into<String>) -> Result<T, RtErr> {
    Err(RtErr { kind, message: message.into() })
}

pub fn key_of(v: &Value) -> Result<Key, RtErr> {
    Ok(match v {
        Value::Int(i) => Key::I(*i as i64),
        Value::Long(i) => Key::I(*i),
        Value::Str(s) => Key::S(s.to_string()),
        Value::Bool(b) => Key::B(*b),
        Value::Char(c) => Key::C(*c),
        Value::Nothing => return rt("NullReferenceException", "a Dictionary key cannot be Nothing"),
        _ => return rt("InvalidCastException", "this value cannot be used as a Dictionary key"),
    })
}

impl Dict {
    pub fn get(&self, k: &Value) -> Result<Option<Value>, RtErr> {
        let key = key_of(k)?;
        Ok(self.map.get(&key).map(|i| self.entries[*i].1.clone()))
    }
    pub fn set(&mut self, k: Value, v: Value) -> Result<(), RtErr> {
        let key = key_of(&k)?;
        match self.map.get(&key) {
            Some(i) => self.entries[*i].1 = v,
            None => {
                self.map.insert(key, self.entries.len());
                self.entries.push((k, v));
            }
        }
        Ok(())
    }
    pub fn remove(&mut self, k: &Value) -> Result<bool, RtErr> {
        let key = key_of(k)?;
        match self.map.remove(&key) {
            Some(i) => {
                self.entries.remove(i);
                for v in self.map.values_mut() {
                    if *v > i {
                        *v -= 1;
                    }
                }
                Ok(true)
            }
            None => Ok(false),
        }
    }
}

pub fn fmt_double(d: f64) -> String {
    if d.is_nan() {
        "NaN".into()
    } else if d.is_infinite() {
        if d > 0.0 { "Infinity".into() } else { "-Infinity".into() }
    } else {
        format!("{}", d)
    }
}

impl Value {
    pub fn str(s: impl AsRef<str>) -> Value {
        Value::Str(Rc::from(s.as_ref()))
    }
    pub fn array(v: Vec<Value>) -> Value {
        Value::Array(Rc::new(RefCell::new(v)))
    }
    pub fn list(v: Vec<Value>) -> Value {
        Value::List(Rc::new(RefCell::new(v)))
    }
    pub fn exc(kind: &str, message: impl Into<String>) -> Value {
        Value::Exc(Rc::new(Exc { kind: kind.to_string(), message: message.into() }))
    }

    pub fn display(&self) -> String {
        match self {
            Value::Nothing => String::new(),
            Value::Bool(b) => if *b { "True".into() } else { "False".into() },
            Value::Int(i) => i.to_string(),
            Value::Long(i) => i.to_string(),
            Value::Double(d) => fmt_double(*d),
            Value::Char(c) => c.to_string(),
            Value::Str(s) => s.to_string(),
            Value::Array(a) | Value::List(a) => {
                let items: Vec<String> = a.borrow().iter().map(|v| v.display()).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Dict(d) => {
                let items: Vec<String> = d.borrow().entries.iter().map(|(k, v)| format!("{}: {}", k.display(), v.display())).collect();
                format!("{{{}}}", items.join(", "))
            }
            Value::Exc(e) => format!("{}: {}", e.kind, e.message),
            Value::Pair(p) => format!("[{}, {}]", p.0.display(), p.1.display()),
            Value::Iter(_) => "<iterator>".into(),
            Value::Obj(o) => o.borrow().name.to_string(),
            Value::Cell(c) => c.borrow().display(),
            Value::Closure(_) => "<function>".into(),
            Value::DateTime(t) => crate::datetime::format(*t, "yyyy-MM-dd HH:mm:ss"),
            Value::TimeSpan(t) => crate::datetime::span_to_string(*t),
            Value::Native(n) => match &*n.borrow() {
                NativeObj::Json(j) => crate::json::to_string(&j.borrow(), false),
                NativeObj::Http(r) => format!("HttpResponse({})", r.status),
                NativeObj::Db(_) => "Database".into(),
                NativeObj::Reader(_) => "DataReader".into(),
                NativeObj::Tcp(_) => "TcpClient".into(),
                NativeObj::TcpServer(_) => "TcpServer".into(),
                NativeObj::Udp(_) => "UdpSocket".into(),
                NativeObj::Server(_) => "WebServer".into(),
                NativeObj::Request(r) => format!("{} {}", r.method, r.path),
                NativeObj::Bitmap(b) => format!("Bitmap {}x{}", b.borrow().w, b.borrow().h),
                NativeObj::Widget(w) => w.borrow().kind.clone(),
                NativeObj::Task(_) => "Task".into(),
                NativeObj::Thread(_) => "Thread".into(),
                NativeObj::Mutex(_) => "Mutex".into(),
                NativeObj::Atomic(a) => a.to_string(),
            },
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Long(i) => Some(*i as f64),
            Value::Double(d) => Some(*d),
            _ => None,
        }
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i as i64),
            Value::Long(i) => Some(*i),
            _ => None,
        }
    }
}

pub fn compare(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::DateTime(x), Value::DateTime(y)) | (Value::TimeSpan(x), Value::TimeSpan(y)) => Some(x.cmp(y)),
        (Value::Str(x), Value::Str(y)) => Some(x.cmp(y)),
        (Value::Char(x), Value::Char(y)) => Some(x.cmp(y)),
        (Value::Bool(x), Value::Bool(y)) => Some(x.cmp(y)),
        _ => {
            if let (Some(x), Some(y)) = (a.as_i64(), b.as_i64()) {
                Some(x.cmp(&y))
            } else {
                let (x, y) = (a.as_f64()?, b.as_f64()?);
                x.partial_cmp(&y)
            }
        }
    }
}

pub fn equals(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Nothing, Value::Nothing) => true,
        (Value::Nothing, _) | (_, Value::Nothing) => false,
        (Value::Array(x), Value::Array(y)) | (Value::List(x), Value::List(y)) => Rc::ptr_eq(x, y),
        (Value::Dict(x), Value::Dict(y)) => Rc::ptr_eq(x, y),
        (Value::Exc(x), Value::Exc(y)) => Rc::ptr_eq(x, y),
        (Value::Obj(x), Value::Obj(y)) => Rc::ptr_eq(x, y),
        (Value::Closure(x), Value::Closure(y)) => Rc::ptr_eq(x, y),
        (Value::Native(x), Value::Native(y)) => {
            Rc::ptr_eq(x, y)
                || match (&*x.borrow(), &*y.borrow()) {
                    (NativeObj::Widget(a), NativeObj::Widget(b)) => Rc::ptr_eq(a, b),
                    (NativeObj::Bitmap(a), NativeObj::Bitmap(b)) => Rc::ptr_eq(a, b),
                    _ => false,
                }
        }
        (Value::Pair(x), Value::Pair(y)) => equals(&x.0, &y.0) && equals(&x.1, &y.1),
        _ => compare(a, b) == Some(Ordering::Equal),
    }
}
