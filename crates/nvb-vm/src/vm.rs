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
}

fn arith(op: &Op, a: &Value, b: &Value) -> Result<Value, RtErr> {
    use Value::*;
    if let (Op::Add, Str(x), Str(y)) = (op, a, b) {
        return Ok(Value::str(format!("{}{}", x, y)));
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
                    })
                    .collect(),
            })
            .collect();
        Vm { classes, bc, consts, stack: Vec::new(), frames: Vec::new(), handlers: Vec::new(), globals, out }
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
                let r = call_method(&name, recv, args)?;
                self.stack.push(r);
            }
            Op::GetProp(n) => {
                let recv = self.pop();
                let name = self.bc.names[n as usize].clone();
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
