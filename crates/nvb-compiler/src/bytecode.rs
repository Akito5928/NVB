use std::fmt::Write;

#[derive(Debug, Clone, PartialEq)]
pub enum Const {
    Nothing,
    Bool(bool),
    Int(i32),
    Long(i64),
    Double(f64),
    Char(char),
    Str(String),
    DateTime(i64),
    TimeSpan(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvTy {
    Byte,
    Short,
    Int,
    Long,
    Single,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Const(u32),
    Nothing,
    Pop,
    Dup,
    LoadLocal(u32),
    StoreLocal(u32),
    LoadGlobal(u32),
    StoreGlobal(u32),
    Add,
    Sub,
    Mul,
    Div,
    IntDiv,
    Mod,
    Pow,
    Neg,
    Concat,
    ConcatN(u32),
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Xor,
    Not,
    Jump(u32),
    JumpIfFalse(u32),
    JumpIfTrue(u32),
    JumpIfNothing(u32),
    JumpIfNotNothing(u32),
    /// function index, argument count
    Call(u32, u32),
    /// name index, argument count
    CallBuiltin(u32, u32),
    /// method name index, argument count (receiver is below the arguments)
    CallMethod(u32, u32),
    GetProp(u32),
    Return,
    MakeArray(u32),
    NewObj(u32, u32),
    Index,
    StoreIndex,
    Conv(ConvTy),
    IterInit,
    /// iterator slot, jump target when exhausted
    IterNext(u32, u32),
    ForTest,
    /// catch handler address
    TryBegin(u32),
    TryEnd,
    Throw,
    /// does the exception on top of the stack match the named type? (pops it, pushes Boolean)
    ExcIsA(u32),
    Print(u32),
    /// allocate an object of runtime class N (all fields at their defaults)
    NewObject(u32),
    /// wrap the top value in a shared cell (captured variable)
    MakeCell,
    LoadCell(u32),
    StoreCell(u32),
    /// function index, number of captured cells on the stack
    MakeClosure(u32, u32),
    /// call the closure below the N arguments
    CallValue(u32),
    /// call an Async function: runs it and pushes a completed Task (function index, argument count)
    CallAsync(u32, u32),
    /// set field by name index: stack = object, value
    SetProp(u32),
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub nparams: usize,
    pub nlocals: usize,
    pub code: Vec<Op>,
    pub lines: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct ClassRt {
    pub name: String,
    pub field_names: Vec<String>,
    pub field_defaults: Vec<Const>,
    /// lowercase names of every base class and interface
    pub ancestors: Vec<String>,
    /// lowercase method name -> function index (inherited methods included)
    pub methods: std::collections::HashMap<String, u32>,
}

#[derive(Debug, Clone)]
pub struct EnumRt {
    /// lowercase enum name
    pub name: String,
    pub flags: bool,
    pub members: Vec<(String, i32)>,
}

#[derive(Debug, Clone, Default)]
pub struct Bytecode {
    pub enums: Vec<EnumRt>,
    pub classes: Vec<ClassRt>,
    pub functions: Vec<Function>,
    pub consts: Vec<Const>,
    pub names: Vec<String>,
    pub global_names: Vec<String>,
    /// Index of the top-level chunk that starts the program.
    pub main: usize,
}

pub fn disassemble(bc: &Bytecode) -> String {
    let mut s = String::new();
    for (i, f) in bc.functions.iter().enumerate() {
        let _ = writeln!(s, "== fn #{} {} (params={}, locals={}) ==", i, f.name, f.nparams, f.nlocals);
        for (pc, op) in f.code.iter().enumerate() {
            let line = f.lines.get(pc).copied().unwrap_or(0);
            let extra = match op {
                Op::Const(c) => format!("   ; {:?}", bc.consts[*c as usize]),
                Op::CallBuiltin(n, _) | Op::CallMethod(n, _) | Op::GetProp(n) | Op::SetProp(n) | Op::NewObj(n, _) | Op::ExcIsA(n) => {
                    format!("   ; {}", bc.names[*n as usize])
                }
                Op::MakeClosure(f2, _) => format!("   ; {}", bc.functions[*f2 as usize].name),
                Op::NewObject(c) => format!("   ; {}", bc.classes[*c as usize].name),
                Op::CallAsync(f2, _) => format!("   ; async {}", bc.functions[*f2 as usize].name),
                Op::Call(f2, _) => format!("   ; {}", bc.functions[*f2 as usize].name),
                Op::LoadGlobal(g) | Op::StoreGlobal(g) => format!("   ; {}", bc.global_names[*g as usize]),
                _ => String::new(),
            };
            let _ = writeln!(s, "{:5} L{:<4} {:?}{}", pc, line, op, extra);
        }
        s.push('\n');
    }
    s
}
