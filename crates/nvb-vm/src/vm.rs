use crate::builtins::*;
use crate::value::*;
use nvb_compiler::{Bytecode, Const, ConvTy, Op};
use std::collections::HashMap;
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

const MAX_FRAMES: usize = 20_000;

struct Frame {
    func: usize,
    pc: usize,
    base: usize,
}

struct Handler {
    frame_depth: usize,
    catch_pc: usize,
    stack_len: usize,
}

/// An exception that nobody caught.
#[derive(Debug, Clone)]
pub struct Uncaught {
    pub kind: String,
    pub message: String,
    /// (function name, source line), innermost first
    pub trace: Vec<(String, u32)>,
}

struct ClassInfoRt {
    field_index: HashMap<String, usize>,
    defaults: Vec<Value>,
}

pub struct Vm {
    classes: Vec<ClassInfoRt>,
    bc: Bytecode,
    consts: Vec<Value>,
    stack: Vec<Value>,
    frames: Vec<Frame>,
    handlers: Vec<Handler>,
    globals: Vec<Value>,
    out: Box<dyn Write>,
    /// tasks that finished with an exception, to report the ones nobody looked at
    failed_tasks: Vec<Value>,
}

fn arith(op: &Op, a: &Value, b: &Value) -> Result<Value, RtErr> {
    use Value::*;
    if let (Op::Add, Str(x), Str(y)) = (op, a, b) {
        return Ok(Value::str(format!("{}{}", x, y)));
    }
    if matches!(a, DateTime(_) | TimeSpan(_)) || matches!(b, DateTime(_) | TimeSpan(_)) {
        let c = match op {
            Op::Add => '+',
            Op::Sub => '-',
            Op::Mul => '*',
            Op::Div => '/',
            _ => '?',
        };
        return match crate::datetime::arith(c, a, b) {
            Some(r) => r,
            None => rt("InvalidCastException", "this operator cannot be applied to date/time values"),
        };
    }
    if matches!(a, Nothing) || matches!(b, Nothing) {
        return rt("NullReferenceException", "Object reference is Nothing");
    }
    let overflow = || rt("OverflowException", "Arithmetic operation resulted in an overflow");
    match op {
        Op::Div => {
            let (x, y) = (a.as_f64(), b.as_f64());
            return match (x, y) {
                (Some(x), Some(y)) => Ok(Double(x / y)),
                _ => rt("InvalidCastException", "numbers expected"),
            };
        }
        Op::Pow => {
            return match (a.as_f64(), b.as_f64()) {
                (Some(x), Some(y)) => Ok(Double(x.powf(y))),
                _ => rt("InvalidCastException", "numbers expected"),
            };
        }
        _ => {}
    }
    if let (Int(x), Int(y)) = (a, b) {
        let r = match op {
            Op::Add => x.checked_add(*y),
            Op::Sub => x.checked_sub(*y),
            Op::Mul => x.checked_mul(*y),
            Op::IntDiv => {
                if *y == 0 {
                    return rt("DivideByZeroException", "Attempted to divide by zero");
                }
                x.checked_div(*y)
            }
            Op::Mod => {
                if *y == 0 {
                    return rt("DivideByZeroException", "Attempted to divide by zero");
                }
                x.checked_rem(*y)
            }
            _ => unreachable!(),
        };
        return r.map(Int).map_or_else(|| overflow(), Ok);
    }
    if let (Some(x), Some(y)) = (a.as_i64(), b.as_i64()) {
        let r = match op {
            Op::Add => x.checked_add(y),
            Op::Sub => x.checked_sub(y),
            Op::Mul => x.checked_mul(y),
            Op::IntDiv => {
                if y == 0 {
                    return rt("DivideByZeroException", "Attempted to divide by zero");
                }
                x.checked_div(y)
            }
            Op::Mod => {
                if y == 0 {
                    return rt("DivideByZeroException", "Attempted to divide by zero");
                }
                x.checked_rem(y)
            }
            _ => unreachable!(),
        };
        return r.map(Long).map_or_else(|| overflow(), Ok);
    }
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => Ok(Double(match op {
            Op::Add => x + y,
            Op::Sub => x - y,
            Op::Mul => x * y,
            Op::Mod => x % y,
            Op::IntDiv => (x / y).trunc(),
            _ => unreachable!(),
        })),
        _ => rt("InvalidCastException", "numbers expected"),
    }
}

fn logic(op: &Op, a: &Value, b: &Value) -> Result<Value, RtErr> {
    use Value::*;
    Ok(match (a, b) {
        (Bool(x), Bool(y)) => Bool(match op {
            Op::And => *x && *y,
            Op::Or => *x || *y,
            _ => *x ^ *y,
        }),
        (Int(x), Int(y)) => Int(match op {
            Op::And => x & y,
            Op::Or => x | y,
            _ => x ^ y,
        }),
        _ => match (a.as_i64(), b.as_i64()) {
            (Some(x), Some(y)) => Long(match op {
                Op::And => x & y,
                Op::Or => x | y,
                _ => x ^ y,
            }),
            _ => return rt("InvalidCastException", "Boolean or integer operands expected"),
        },
    })
}

impl Vm {
    pub fn new(bc: Bytecode, out: Box<dyn Write>) -> Self {
        let consts = bc
            .consts
            .iter()
            .map(|c| match c {
                Const::Nothing => Value::Nothing,
                Const::Bool(b) => Value::Bool(*b),
                Const::Int(i) => Value::Int(*i),
                Const::Long(i) => Value::Long(*i),
                Const::Double(d) => Value::Double(*d),
                Const::Char(c) => Value::Char(*c),
                Const::Str(s) => Value::str(s),
                Const::DateTime(t) => Value::DateTime(*t),
                Const::TimeSpan(t) => Value::TimeSpan(*t),
            })
            .collect();
        let globals = vec![Value::Nothing; bc.global_names.len()];
        let classes = bc
            .classes
            .iter()
            .map(|c| ClassInfoRt {
                field_index: c.field_names.iter().enumerate().map(|(i, n)| (n.clone(), i)).collect(),
                defaults: c
                    .field_defaults
                    .iter()
                    .map(|d| match d {
                        Const::Nothing => Value::Nothing,
                        Const::Bool(b) => Value::Bool(*b),
                        Const::Int(i) => Value::Int(*i),
                        Const::Long(i) => Value::Long(*i),
                        Const::Double(d) => Value::Double(*d),
                        Const::Char(c) => Value::Char(*c),
                        Const::Str(s) => Value::str(s),
                        Const::DateTime(t) => Value::DateTime(*t),
                        Const::TimeSpan(t) => Value::TimeSpan(*t),
                    })
                    .collect(),
            })
            .collect();
        Vm { classes, bc, consts, stack: Vec::new(), frames: Vec::new(), handlers: Vec::new(), globals, out, failed_tasks: Vec::new() }
    }

    pub fn run(&mut self) -> Result<(), Uncaught> {
        let main = self.bc.main;
        self.push_frame(main, 0);
        let result = loop {
            match self.step() {
                Ok(true) => break Ok(()),
                Ok(false) => {}
                Err(e) => {
                    if let Err(u) = self.throw(Value::exc(e.kind, e.message)) {
                        break Err(u);
                    }
                }
            }
        };
        let _ = self.out.flush();
        result
    }

    fn finished_task(&mut self, r: Result<Value, RtErr>) -> Value {
        let failed = r.is_err();
        let t = crate::threading::completed(r);
        if failed {
            self.failed_tasks.push(t.clone());
        }
        t
    }

    /// Exceptions of tasks that were never awaited or inspected.
    pub fn unobserved_task_errors(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for t in &self.failed_tasks {
            if let Value::Native(n) = t {
                if let NativeObj::Task(d) = &*n.borrow() {
                    if let (false, Some(e)) = (d.observed.get(), &d.error) {
                        out.push((e.kind.to_string(), e.message.clone()));
                    }
                }
            }
        }
        out
    }

    fn push_frame(&mut self, func: usize, argc: usize) {
        let base = self.stack.len() - argc;
        let nlocals = self.bc.functions[func].nlocals;
        for _ in argc..nlocals {
            self.stack.push(Value::Nothing);
        }
        self.frames.push(Frame { func, pc: 0, base });
    }

    fn trace(&self) -> Vec<(String, u32)> {
        self.frames
            .iter()
            .rev()
            .map(|f| {
                let func = &self.bc.functions[f.func];
                let pc = f.pc.saturating_sub(1);
                (func.name.clone(), func.lines.get(pc).copied().unwrap_or(0))
            })
            .collect()
    }

    /// Start unwinding with `exc`. Returns Err if no handler exists.
    fn throw(&mut self, exc: Value) -> Result<(), Uncaught> {
        let (kind, message) = match &exc {
            Value::Exc(e) => (e.kind.clone(), e.message.clone()),
            Value::Nothing => ("NullReferenceException".to_string(), "Throw of Nothing".to_string()),
            other => ("Exception".to_string(), other.display()),
        };
        match self.handlers.pop() {
            Some(h) => {
                self.frames.truncate(h.frame_depth);
                self.stack.truncate(h.stack_len);
                self.stack.push(exc);
                self.frames.last_mut().unwrap().pc = h.catch_pc;
                Ok(())
            }
            None => Err(Uncaught { kind, message, trace: self.trace() }),
        }
    }

    /// Convert a value to text, calling a user-defined `ToString` for objects.
    fn text(&mut self, v: &Value) -> Result<String, RtErr> {
        match v {
            Value::Obj(o) => {
                let (ci, name) = {
                    let o = o.borrow();
                    (o.class, o.name.to_string())
                };
                match self.bc.classes[ci].methods.get("tostring").copied() {
                    Some(f) => {
                        let r = self.call_sync(f as usize, vec![v.clone()])?;
                        Ok(match r {
                            Value::Str(s) => s.to_string(),
                            other => other.display(),
                        })
                    }
                    None => Ok(name),
                }
            }
            Value::Array(a) | Value::List(a) => {
                let items: Vec<Value> = a.borrow().clone();
                let mut parts = Vec::new();
                for i in &items {
                    parts.push(self.text(i)?);
                }
                Ok(format!("[{}]", parts.join(", ")))
            }
            Value::Dict(d) => {
                let entries: Vec<(Value, Value)> = d.borrow().entries.clone();
                let mut parts = Vec::new();
                for (k, val) in &entries {
                    parts.push(format!("{}: {}", self.text(k)?, self.text(val)?));
                }
                Ok(format!("{{{}}}", parts.join(", ")))
            }
            Value::Pair(p) => {
                let (k, val) = (p.0.clone(), p.1.clone());
                Ok(format!("[{}, {}]", self.text(&k)?, self.text(&val)?))
            }
            other => Ok(other.display()),
        }
    }

    pub fn call_value_sync(&mut self, f: &Value, args: Vec<Value>) -> Result<Value, RtErr> {
        match f {
            Value::Closure(c) => {
                let mut all: Vec<Value> = c.caps.iter().map(|cap| Value::Cell(cap.clone())).collect();
                all.extend(args);
                self.call_sync(c.func, all)
            }
            Value::Nothing => rt("NullReferenceException", "a function value is Nothing"),
            _ => rt("InvalidCastException", "this value is not callable"),
        }
    }

    /// List/Array methods that take a function: ForEach, Where, Select, Any, All.
    fn functional_method(&mut self, name: &str, items: Vec<Value>, f: Value) -> Result<Option<Value>, RtErr> {
        Ok(Some(match name {
            "foreach" => {
                for i in items {
                    self.call_value_sync(&f, vec![i])?;
                }
                Value::Nothing
            }
            "where" => {
                let mut out = Vec::new();
                for i in items {
                    if let Value::Bool(true) = self.call_value_sync(&f, vec![i.clone()])? {
                        out.push(i);
                    }
                }
                Value::list(out)
            }
            "select" => {
                let mut out = Vec::new();
                for i in items {
                    out.push(self.call_value_sync(&f, vec![i])?);
                }
                Value::list(out)
            }
            "any" | "all" => {
                let want_any = name == "any";
                let mut result = !want_any;
                for i in items {
                    let b = matches!(self.call_value_sync(&f, vec![i])?, Value::Bool(true));
                    if want_any && b {
                        result = true;
                        break;
                    }
                    if !want_any && !b {
                        result = false;
                        break;
                    }
                }
                Value::Bool(result)
            }
            _ => return Ok(None),
        }))
    }

    /// Run a function to completion from inside an instruction (used for ToString).
    fn call_sync(&mut self, func: usize, args: Vec<Value>) -> Result<Value, RtErr> {
        let depth = self.frames.len();
        let hdepth = self.handlers.len();
        let stack_before = self.stack.len();
        let n = args.len();
        for a in args {
            self.stack.push(a);
        }
        self.push_frame(func, n);
        loop {
            match self.step() {
                Ok(true) => return rt("InvalidOperationException", "unexpected end of program"),
                Ok(false) => {
                    if self.frames.len() == depth {
                        return Ok(self.pop());
                    }
                }
                Err(e) => {
                    if self.handlers.len() > hdepth {
                        let exc = Value::exc(e.kind, e.message);
                        let _ = self.throw(exc);
                    } else {
                        self.frames.truncate(depth);
                        self.stack.truncate(stack_before);
                        return Err(e);
                    }
                }
            }
        }
    }

    fn is_instance(&self, v: &Value, target: &str) -> bool {
        match v {
            Value::Obj(o) => {
                let o = o.borrow();
                let own = self.bc.classes[o.class].name.to_lowercase();
                own == target || self.bc.classes[o.class].ancestors.iter().any(|a| a == target)
            }
            Value::Int(_) => matches!(target, "integer" | "short" | "byte"),
            Value::Long(_) => target == "long",
            Value::Double(_) => matches!(target, "double" | "single"),
            Value::Str(_) => target == "string",
            Value::Bool(_) => target == "boolean",
            Value::Char(_) => target == "char",
            Value::Exc(e) => target == "exception" || e.kind.eq_ignore_ascii_case(target) || crate::builtins::exc_is_a(&e.kind, target),
            _ => false,
        }
    }

    fn native_prop(&mut self, recv: &Value, name: &str) -> Result<Value, RtErr> {
        match recv {
            Value::DateTime(_) | Value::TimeSpan(_) => crate::datetime::get_prop(recv, name),
            Value::Native(n) => {
                let b = n.borrow();
                match &*b {
                    NativeObj::Json(j) => crate::json::get_prop(j, name),
                    NativeObj::Http(r) => crate::net::http_prop(r, name),
                    NativeObj::Db(d) => crate::data::db_prop(d, name),
                    NativeObj::Reader(r) => crate::data::reader_prop(r, name),
                    NativeObj::Tcp(c) => match name {
                        "connected" => Ok(Value::Bool(c.reader.is_some())),
                        _ => rt("InvalidOperationException", format!("TcpClient has no property '{}'", name)),
                    },
                    NativeObj::TcpServer(l) => match name {
                        "port" => Ok(Value::Int(l.local_addr().map(|a| a.port() as i32).unwrap_or(0))),
                        _ => rt("InvalidOperationException", format!("TcpServer has no property '{}'", name)),
                    },
                    NativeObj::Udp(u) => match name {
                        "port" => Ok(Value::Int(u.local_addr().map(|a| a.port() as i32).unwrap_or(0))),
                        _ => rt("InvalidOperationException", format!("UdpSocket has no property '{}'", name)),
                    },
                    NativeObj::Server(s) => crate::web::server_prop(s, name),
                    NativeObj::Request(r) => crate::web::request_prop(r, name),
                    NativeObj::Bitmap(bm) => crate::graphics::get_prop(&bm.borrow(), name),
                    NativeObj::Widget(w) => crate::gui::get_prop(&w.borrow(), name),
                    NativeObj::Task(d) => match name {
                        "result" => crate::threading::await_task(recv),
                        "iscompleted" => Ok(Value::Bool(true)),
                        "isfaulted" => {
                            d.observed.set(true);
                            Ok(Value::Bool(d.error.is_some()))
                        }
                        _ => rt("InvalidOperationException", format!("Task has no property '{}'", name)),
                    },
                    NativeObj::Thread(_) => match name {
                        "isalive" => Ok(Value::Bool(false)),
                        _ => rt("InvalidOperationException", format!("Thread has no property '{}'", name)),
                    },
                    NativeObj::Mutex(m) => match name {
                        "islocked" => Ok(Value::Bool(*m)),
                        _ => rt("InvalidOperationException", format!("Mutex has no property '{}'", name)),
                    },
                    NativeObj::Atomic(a) => match name {
                        "value" => Ok(i32::try_from(*a).map(Value::Int).unwrap_or(Value::Long(*a))),
                        _ => rt("InvalidOperationException", format!("AtomicInteger has no property '{}'", name)),
                    },
                }
            }
            _ => rt("InvalidOperationException", "not a native value"),
        }
    }

    fn native_set(&mut self, obj: &Value, name: &str, v: Value) -> Result<(), RtErr> {
        if let Value::Native(n) = obj {
            if let NativeObj::Widget(w) = &*n.borrow() {
                return crate::gui::set_prop(&mut w.borrow_mut(), name, v);
            }
        }
        rt("InvalidOperationException", format!("the property '{}' cannot be set", name))
    }

    fn native_call(&mut self, recv: &Value, name: &str, args: Vec<Value>) -> Result<Value, RtErr> {
        match recv {
            Value::DateTime(_) | Value::TimeSpan(_) => crate::datetime::call_method(recv, name, &args),
            Value::Native(n) => {
                enum K {
                    Server(Rc<crate::web::ServerState>),
                    Widget(crate::gui::WidgetRef),
                    Thread,
                    Task,
                    Other,
                }
                let k = match &*n.borrow() {
                    NativeObj::Server(s) => K::Server(s.clone()),
                    NativeObj::Widget(w) => K::Widget(w.clone()),
                    NativeObj::Thread(_) => K::Thread,
                    NativeObj::Task(_) => K::Task,
                    _ => K::Other,
                };
                match k {
                    K::Server(s) => return crate::web::server_method(self, &s, name, &args),
                    K::Widget(w) => {
                        if let Some(r) = crate::gui::interact(self, &w, name, &args)? {
                            return Ok(r);
                        }
                        if let Some(r) = crate::gui::call_method(&w, name, &args)? {
                            return Ok(r);
                        }
                        return rt("InvalidOperationException", format!("widget has no method '{}'", name));
                    }
                    K::Thread => return crate::threading::thread_method(self, n, name),
                    K::Task => {
                        return match name {
                            "wait" => crate::threading::await_task(recv).map(|_| Value::Nothing),
                            _ => rt("InvalidOperationException", format!("Task has no method '{}'", name)),
                        }
                    }
                    K::Other => {}
                }
                let mut b = n.borrow_mut();
                match &mut *b {
                    NativeObj::Json(j) => crate::json::call_method(j, name, &args),
                    NativeObj::Http(r) => crate::net::http_method(r, name, &args),
                    NativeObj::Db(d) => crate::data::db_method(d, name, &args),
                    NativeObj::Reader(r) => crate::data::reader_method(r, name, &args),
                    NativeObj::Tcp(c) => crate::net::tcp_method(c, name, &args),
                    NativeObj::TcpServer(l) => crate::net::tcp_server_method(l, name),
                    NativeObj::Udp(u) => crate::net::udp_method(u, name, &args),
                    NativeObj::Request(r) => crate::web::request_method(r, name, &args),
                    NativeObj::Bitmap(bm) => crate::graphics::call_method(bm, name, &args),
                    NativeObj::Mutex(m) => crate::threading::mutex_method(m, name),
                    NativeObj::Atomic(a) => crate::threading::atomic_method(a, name, &args),
                    NativeObj::Server(_) | NativeObj::Widget(_) | NativeObj::Thread(_) | NativeObj::Task(_) => unreachable!(),
                }
            }
            _ => rt("InvalidOperationException", "not a native value"),
        }
    }

    fn find_enum(&self, args: &[Value]) -> Result<&nvb_compiler::EnumRt, RtErr> {
        let name = args[0].display();
        match self.bc.enums.iter().find(|e| e.name == name) {
            Some(e) => Ok(e),
            None => rt("InvalidOperationException", format!("unknown enum '{}'", name)),
        }
    }

    fn enum_to_string(&self, args: &[Value]) -> Result<Value, RtErr> {
        let en = self.find_enum(args)?;
        let v = match &args[1] {
            Value::Int(i) => *i,
            Value::Nothing => return rt("NullReferenceException", "Object reference is Nothing"),
            other => other.as_i64().unwrap_or(0) as i32,
        };
        if !en.flags {
            return Ok(Value::str(match en.members.iter().find(|m| m.1 == v) {
                Some(m) => m.0.clone(),
                None => v.to_string(),
            }));
        }
        if let Some(m) = en.members.iter().find(|m| m.1 == v) {
            return Ok(Value::str(m.0.clone()));
        }
        let mut names = Vec::new();
        let mut rest = v;
        for m in &en.members {
            if m.1 != 0 && (v & m.1) == m.1 {
                names.push(m.0.clone());
                rest &= !m.1;
            }
        }
        if names.is_empty() || rest != 0 {
            return Ok(Value::str(v.to_string()));
        }
        Ok(Value::str(names.join(", ")))
    }

    fn enum_parse(&self, args: &[Value]) -> Result<Value, RtErr> {
        let en = self.find_enum(args)?;
        let text = match &args[1] {
            Value::Str(s) => s.to_string(),
            _ => return rt("NullReferenceException", "Object reference is Nothing"),
        };
        let mut total: i32 = 0;
        for part in text.split(',') {
            let p = part.trim();
            if p.is_empty() || (!en.flags && text.contains(',')) {
                return rt("ArgumentException", format!("'{}' is not a valid value", text));
            }
            if let Some(m) = en.members.iter().find(|m| m.0.eq_ignore_ascii_case(p)) {
                total |= m.1;
            } else if let Ok(n) = p.parse::<i32>() {
                total |= n;
            } else {
                return rt("ArgumentException", format!("'{}' is not a member of the enumeration", p));
            }
        }
        Ok(Value::Int(total))
    }

    fn pop(&mut self) -> Value {
        self.stack.pop().expect("VM stack underflow")
    }

    fn pop_n(&mut self, n: usize) -> Vec<Value> {
        let at = self.stack.len() - n;
        self.stack.split_off(at)
    }

    fn pop_bool(&mut self) -> Result<bool, RtErr> {
        match self.pop() {
            Value::Bool(b) => Ok(b),
            Value::Nothing => rt("NullReferenceException", "a Boolean value was expected but found Nothing"),
            _ => rt("InvalidCastException", "a Boolean value was expected"),
        }
    }

    fn set_pc(&mut self, t: u32) {
        self.frames.last_mut().unwrap().pc = t as usize;
    }

    /// Execute one instruction. Ok(true) when the program finished.
    fn step(&mut self) -> Result<bool, RtErr> {
        let (fi, pc, base) = {
            let f = self.frames.last().unwrap();
            (f.func, f.pc, f.base)
        };
        let op = self.bc.functions[fi].code[pc];
        self.frames.last_mut().unwrap().pc += 1;
        match op {
            Op::Const(i) => {
                let v = self.consts[i as usize].clone();
                self.stack.push(v);
            }
            Op::Nothing => self.stack.push(Value::Nothing),
            Op::Pop => {
                self.pop();
            }
            Op::Dup => {
                let v = self.stack.last().unwrap().clone();
                self.stack.push(v);
            }
            Op::LoadLocal(s) => {
                let v = self.stack[base + s as usize].clone();
                self.stack.push(v);
            }
            Op::StoreLocal(s) => {
                let v = self.pop();
                self.stack[base + s as usize] = v;
            }
            Op::LoadGlobal(g) => {
                let v = self.globals[g as usize].clone();
                self.stack.push(v);
            }
            Op::StoreGlobal(g) => {
                let v = self.pop();
                self.globals[g as usize] = v;
            }
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::IntDiv | Op::Mod | Op::Pow => {
                let b = self.pop();
                let a = self.pop();
                let r = arith(&op, &a, &b)?;
                self.stack.push(r);
            }
            Op::And | Op::Or | Op::Xor => {
                let b = self.pop();
                let a = self.pop();
                let r = logic(&op, &a, &b)?;
                self.stack.push(r);
            }
            Op::Neg => {
                let v = self.pop();
                let r = match v {
                    Value::Int(i) => i.checked_neg().map(Value::Int).map_or_else(|| rt("OverflowException", "negation overflow"), Ok)?,
                    Value::Long(i) => i.checked_neg().map(Value::Long).map_or_else(|| rt("OverflowException", "negation overflow"), Ok)?,
                    Value::Double(d) => Value::Double(-d),
                    Value::TimeSpan(t) => Value::TimeSpan(-t),
                    Value::Nothing => return rt("NullReferenceException", "Object reference is Nothing"),
                    _ => return rt("InvalidCastException", "a number was expected"),
                };
                self.stack.push(r);
            }
            Op::Not => {
                let v = self.pop();
                let r = match v {
                    Value::Bool(b) => Value::Bool(!b),
                    Value::Int(i) => Value::Int(!i),
                    Value::Long(i) => Value::Long(!i),
                    Value::Nothing => return rt("NullReferenceException", "Object reference is Nothing"),
                    _ => return rt("InvalidCastException", "Boolean or integer expected"),
                };
                self.stack.push(r);
            }
            Op::Concat => {
                let b = self.pop();
                let a = self.pop();
                let s = format!("{}{}", self.text(&a)?, self.text(&b)?);
                self.stack.push(Value::str(s));
            }
            Op::ConcatN(n) => {
                let parts = self.pop_n(n as usize);
                let mut s = String::new();
                for p in &parts {
                    s.push_str(&self.text(p)?);
                }
                self.stack.push(Value::str(s));
            }
            Op::Eq | Op::Ne => {
                let b = self.pop();
                let a = self.pop();
                let r = equals(&a, &b);
                self.stack.push(Value::Bool(if op == Op::Eq { r } else { !r }));
            }
            Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                let b = self.pop();
                let a = self.pop();
                if matches!(a, Value::Nothing) || matches!(b, Value::Nothing) {
                    return rt("NullReferenceException", "Object reference is Nothing");
                }
                let r = match compare(&a, &b) {
                    Some(o) => match op {
                        Op::Lt => o.is_lt(),
                        Op::Le => o.is_le(),
                        Op::Gt => o.is_gt(),
                        _ => o.is_ge(),
                    },
                    None => false, // NaN comparisons
                };
                self.stack.push(Value::Bool(r));
            }
            Op::Jump(t) => self.set_pc(t),
            Op::JumpIfFalse(t) => {
                if !self.pop_bool()? {
                    self.set_pc(t);
                }
            }
            Op::JumpIfTrue(t) => {
                if self.pop_bool()? {
                    self.set_pc(t);
                }
            }
            Op::JumpIfNothing(t) => {
                if matches!(self.pop(), Value::Nothing) {
                    self.set_pc(t);
                }
            }
            Op::JumpIfNotNothing(t) => {
                if !matches!(self.pop(), Value::Nothing) {
                    self.set_pc(t);
                }
            }
            Op::Call(f, argc) => {
                if self.frames.len() >= MAX_FRAMES {
                    return rt("InvalidOperationException", "stack overflow: recursion is too deep");
                }
                self.push_frame(f as usize, argc as usize);
            }
            Op::CallBuiltin(n, argc) => {
                let args = self.pop_n(argc as usize);
                let name = self.bc.names[n as usize].clone();
                let args = if matches!(name.as_str(), "CStr" | "Console.Write" | "Console.WriteLine") {
                    let mut out = Vec::new();
                    for a in args {
                        out.push(if matches!(a, Value::Obj(_) | Value::List(_) | Value::Array(_) | Value::Dict(_)) { Value::str(self.text(&a)?) } else { a });
                    }
                    out
                } else {
                    args
                };
                let r = match name.as_str() {
                    "Application.Run" => {
                        let w = crate::gui::widget_of(&args[0])?;
                        match crate::gui::backend() {
                            Some(f) => {
                                f(self, w).map_err(|e| RtErr { kind: "InvalidOperationException", message: format!("GUI error: {}", e) })?;
                                Value::Nothing
                            }
                            None => return rt("InvalidOperationException", "this build of nvb cannot open windows: use the GUI-enabled build (see docs/gui.md)"),
                        }
                    }
                    "Task.Run" => {
                        let r = self.call_value_sync(&args[0], vec![]);
                        self.finished_task(r)
                    }
                    "Task.Await" => crate::threading::await_task(&args[0])?,
                    "Task.Delay" => {
                        std::thread::sleep(std::time::Duration::from_millis(args[0].as_i64().unwrap_or(0).max(0) as u64));
                        crate::threading::completed(Ok(Value::Nothing))
                    }
                    n if n.ends_with("Async") && n != "Task.Async" => {
                        let r = call_builtin(&n[..n.len() - 5], args, &mut *self.out);
                        self.finished_task(r)
                    }
                    "TypeOf" => Value::Bool(self.is_instance(&args[0], &args[1].display())),
                    "TryCast" => {
                        if self.is_instance(&args[0], &args[1].display()) { args[0].clone() } else { Value::Nothing }
                    }
                    "CastCheck" => {
                        if args.len() < 2 || matches!(args[0], Value::Nothing) || self.is_instance(&args[0], &args[1].display()) {
                            args[0].clone()
                        } else {
                            let from = match &args[0] {
                                Value::Obj(o) => o.borrow().name.to_string(),
                                other => format!("{:?}", other).split('(').next().unwrap_or("value").to_string(),
                            };
                            let want = args[1].display();
                            let want = self.bc.classes.iter().find(|c| c.name.to_lowercase() == want).map(|c| c.name.clone()).unwrap_or(want);
                            return rt("InvalidCastException", format!("Unable to cast object of type '{}' to type '{}'", from, want));
                        }
                    }
                    "Enum.ToString" => self.enum_to_string(&args)?,
                    "Enum.Parse" => self.enum_parse(&args)?,
                    _ => call_builtin(&name, args, &mut *self.out)?,
                };
                self.stack.push(r);
            }
            Op::CallMethod(n, argc) => {
                let ri = self.stack.len() - argc as usize - 1;
                if let Value::Obj(o) = &self.stack[ri] {
                    let ci = o.borrow().class;
                    let name = &self.bc.names[n as usize];
                    if let Some(f) = self.bc.classes[ci].methods.get(name.as_str()).copied() {
                        if self.frames.len() >= MAX_FRAMES {
                            return rt("InvalidOperationException", "stack overflow: recursion is too deep");
                        }
                        self.push_frame(f as usize, argc as usize + 1);
                        return Ok(false);
                    }
                    if name == "tostring" {
                        let recv = self.stack[ri].clone();
                        let t = self.text(&recv)?;
                        self.stack.truncate(ri);
                        self.stack.push(Value::str(t));
                        return Ok(false);
                    }
                    return rt("InvalidOperationException", format!("object has no method '{}'", name));
                }
                let args = self.pop_n(argc as usize);
                let recv = self.pop();
                let name = self.bc.names[n as usize].clone();
                if matches!(recv, Value::Native(_) | Value::DateTime(_) | Value::TimeSpan(_)) {
                    let r = self.native_call(&recv, &name, args)?;
                    self.stack.push(r);
                    return Ok(false);
                }
                if let (Value::List(l) | Value::Array(l), true) = (&recv, matches!(name.as_str(), "foreach" | "where" | "select" | "any" | "all")) {
                    let items = l.borrow().clone();
                    if let Some(r) = self.functional_method(&name, items, args[0].clone())? {
                        self.stack.push(r);
                        return Ok(false);
                    }
                }
                let r = call_method(&name, recv, args)?;
                self.stack.push(r);
            }
            Op::GetProp(n) => {
                let recv = self.pop();
                let name = self.bc.names[n as usize].clone();
                if matches!(recv, Value::Native(_) | Value::DateTime(_) | Value::TimeSpan(_)) {
                    let r = self.native_prop(&recv, &name)?;
                    self.stack.push(r);
                    return Ok(false);
                }
                if let Value::Obj(o) = &recv {
                    let o = o.borrow();
                    return match self.classes[o.class].field_index.get(&name) {
                        Some(i) => {
                            let v = o.fields[*i].clone();
                            drop(o);
                            self.stack.push(v);
                            Ok(false)
                        }
                        None => rt("InvalidOperationException", format!("object has no field '{}'", name)),
                    };
                }
                let r = get_prop(&name, &recv)?;
                self.stack.push(r);
            }
            Op::Return => {
                let v = self.pop();
                let fr = self.frames.pop().unwrap();
                self.stack.truncate(fr.base);
                if self.frames.is_empty() {
                    return Ok(true);
                }
                self.stack.push(v);
            }
            Op::MakeArray(n) => {
                let items = self.pop_n(n as usize);
                self.stack.push(Value::array(items));
            }
            Op::NewObj(n, argc) => {
                let args = self.pop_n(argc as usize);
                let name = self.bc.names[n as usize].clone();
                let r = new_obj(&name, args)?;
                self.stack.push(r);
            }
            Op::Index => {
                let idx = self.pop();
                let obj = self.pop();
                let r = index_get(&obj, &idx)?;
                self.stack.push(r);
            }
            Op::StoreIndex => {
                let v = self.pop();
                let idx = self.pop();
                let obj = self.pop();
                index_set(&obj, &idx, v)?;
            }
            Op::Conv(c) => {
                let v = self.pop();
                if matches!(v, Value::Nothing) {
                    return rt("NullReferenceException", "Object reference is Nothing");
                }
                let kind = match c {
                    ConvTy::Byte => "byte",
                    ConvTy::Short => "short",
                    ConvTy::Int => "int",
                    ConvTy::Long => "long",
                    ConvTy::Single => "single",
                    ConvTy::Double => "double",
                };
                // widening conversions of an already-typed value are cheap and cannot fail
                let r = convert_num(&v, kind)?;
                self.stack.push(r);
            }
            Op::IterInit => {
                let v = self.pop();
                let items = iter_items(&v)?;
                self.stack.push(Value::Iter(Rc::new(RefCell::new(IterState { items, idx: 0 }))));
            }
            Op::IterNext(slot, done) => {
                let it = self.stack[base + slot as usize].clone();
                if let Value::Iter(st) = it {
                    let mut st = st.borrow_mut();
                    if st.idx < st.items.len() {
                        let v = st.items[st.idx].clone();
                        st.idx += 1;
                        drop(st);
                        self.stack.push(v);
                    } else {
                        drop(st);
                        self.set_pc(done);
                    }
                }
            }
            Op::ForTest => {
                let step = self.pop();
                let end = self.pop();
                let i = self.pop();
                let s = step.as_f64().unwrap_or(0.0);
                if s == 0.0 {
                    return rt("InvalidOperationException", "the Step of a For loop cannot be zero");
                }
                let o = compare(&i, &end);
                let r = match o {
                    Some(o) => if s > 0.0 { o.is_le() } else { o.is_ge() },
                    None => false,
                };
                self.stack.push(Value::Bool(r));
            }
            Op::TryBegin(t) => {
                self.handlers.push(Handler { frame_depth: self.frames.len(), catch_pc: t as usize, stack_len: self.stack.len() });
            }
            Op::TryEnd => {
                self.handlers.pop();
            }
            Op::Throw => {
                let exc = self.pop();
                // unwinding happens in the run loop via an error carrying the exception
                match &exc {
                    Value::Exc(e) => {
                        return Err(RtErr { kind: leak_kind(&e.kind), message: e.message.clone() });
                    }
                    _ => return rt("NullReferenceException", "Throw of Nothing"),
                }
            }
            Op::ExcIsA(n) => {
                let v = self.pop();
                let target = self.bc.names[n as usize].clone();
                let r = match &v {
                    Value::Exc(e) => exc_is_a(&e.kind, &target),
                    _ => false,
                };
                self.stack.push(Value::Bool(r));
            }
            Op::CallAsync(f, argc) => {
                if self.frames.len() >= MAX_FRAMES {
                    return rt("InvalidOperationException", "stack overflow: recursion is too deep");
                }
                let args = self.pop_n(argc as usize);
                let r = self.call_sync(f as usize, args);
                let t = self.finished_task(r);
                self.stack.push(t);
            }
            Op::MakeCell => {
                let v = self.pop();
                self.stack.push(Value::Cell(Rc::new(RefCell::new(v))));
            }
            Op::LoadCell(s) => {
                let v = match &self.stack[base + s as usize] {
                    Value::Cell(c) => c.borrow().clone(),
                    other => other.clone(),
                };
                self.stack.push(v);
            }
            Op::StoreCell(s) => {
                let v = self.pop();
                match &self.stack[base + s as usize] {
                    Value::Cell(c) => *c.borrow_mut() = v,
                    _ => self.stack[base + s as usize] = v,
                }
            }
            Op::MakeClosure(f, n) => {
                let cells = self.pop_n(n as usize);
                let caps = cells
                    .into_iter()
                    .map(|c| match c {
                        Value::Cell(rc) => rc,
                        other => Rc::new(RefCell::new(other)),
                    })
                    .collect();
                self.stack.push(Value::Closure(Rc::new(Closure { func: f as usize, caps })));
            }
            Op::CallValue(argc) => {
                let idx = self.stack.len() - argc as usize - 1;
                let callee = self.stack.remove(idx);
                match callee {
                    Value::Closure(c) => {
                        if self.frames.len() >= MAX_FRAMES {
                            return rt("InvalidOperationException", "stack overflow: recursion is too deep");
                        }
                        for (k, cap) in c.caps.iter().enumerate() {
                            self.stack.insert(idx + k, Value::Cell(cap.clone()));
                        }
                        self.push_frame(c.func, argc as usize + c.caps.len());
                    }
                    Value::Nothing => return rt("NullReferenceException", "a function value is Nothing"),
                    _ => return rt("InvalidCastException", "this value is not callable"),
                }
            }
            Op::NewObject(ci) => {
                let name: Rc<str> = Rc::from(self.bc.classes[ci as usize].name.as_str());
                let fields = self.classes[ci as usize].defaults.clone();
                self.stack.push(Value::Obj(Rc::new(RefCell::new(Object { class: ci as usize, name, fields }))));
            }
            Op::SetProp(n) => {
                let v = self.pop();
                let obj = self.pop();
                let name = &self.bc.names[n as usize];
                match &obj {
                    Value::Obj(o) => {
                        let ci = o.borrow().class;
                        match self.classes[ci].field_index.get(name.as_str()) {
                            Some(i) => o.borrow_mut().fields[*i] = v,
                            None => return rt("InvalidOperationException", format!("object has no field '{}'", name)),
                        }
                    }
                    Value::Nothing => return rt("NullReferenceException", "Object reference is Nothing"),
                    Value::Native(_) => {
                        let nm = self.bc.names[n as usize].clone();
                        self.native_set(&obj, &nm, v)?;
                    }
                    _ => return rt("InvalidOperationException", "cannot set a property on this value"),
                }
            }
            Op::Print(n) => {
                let parts = self.pop_n(n as usize);
                let mut line: Vec<String> = Vec::new();
                for p in &parts {
                    line.push(self.text(p)?);
                }
                let _ = writeln!(self.out, "{}", line.join(" "));
            }
        }
        Ok(false)
    }
}

/// Exception kinds are a closed set, so they can be mapped back to static strings.
fn leak_kind(kind: &str) -> &'static str {
    crate::builtins::EXCEPTIONS.iter().copied().find(|k| *k == kind).unwrap_or("Exception")
}
