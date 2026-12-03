use crate::bytecode::*;
use nvb_syntax::*;
use std::collections::HashMap;

enum Ctrl {
    Loop { kind: LoopKind, breaks: Vec<usize>, continues: Vec<usize> },
    Try { finally: Option<Vec<Stmt>> },
}

struct FnCtx {
    code: Vec<Op>,
    lines: Vec<u32>,
    scopes: Vec<HashMap<String, u32>>,
    nlocals: u32,
    ctrl: Vec<Ctrl>,
    line: u32,
    is_sub: bool,
    ret_ty: Ty,
}

impl FnCtx {
    fn new(is_sub: bool, ret_ty: Ty) -> Self {
        FnCtx { code: Vec::new(), lines: Vec::new(), scopes: vec![HashMap::new()], nlocals: 0, ctrl: Vec::new(), line: 0, is_sub, ret_ty }
    }
}

struct Compiler {
    bc: Bytecode,
    const_map: HashMap<String, u32>,
    name_map: HashMap<String, u32>,
    func_index: HashMap<String, u32>,
    global_index: HashMap<String, u32>,
    class_index: HashMap<String, u32>,
    f: FnCtx,
}

fn set_target(op: &mut Op, t: u32) {
    match op {
        Op::Jump(x) | Op::JumpIfFalse(x) | Op::JumpIfTrue(x) | Op::JumpIfNothing(x) | Op::JumpIfNotNothing(x) | Op::TryBegin(x) => *x = t,
        Op::IterNext(_, x) => *x = t,
        _ => panic!("set_target on non-jump {:?}", op),
    }
}

fn conv_of(t: &Ty) -> Option<ConvTy> {
    Some(match t {
        Ty::Byte => ConvTy::Byte,
        Ty::Short => ConvTy::Short,
        Ty::Integer => ConvTy::Int,
        Ty::Long => ConvTy::Long,
        Ty::Single => ConvTy::Single,
        Ty::Double => ConvTy::Double,
        _ => return None,
    })
}

pub fn default_const(t: &Ty) -> Const {
    match t {
        Ty::Integer | Ty::Byte | Ty::Short => Const::Int(0),
        Ty::Long => Const::Long(0),
        Ty::Double | Ty::Single => Const::Double(0.0),
        Ty::Boolean => Const::Bool(false),
        Ty::Enum(_) => Const::Int(0),
        Ty::Char => Const::Char('\0'),
        Ty::String => Const::Str(String::new()),
        _ => Const::Nothing,
    }
}

fn collect_funcs<'a>(stmts: &'a [Stmt], module: Option<&'a str>, out: &mut Vec<(&'a FuncDecl, Option<&'a str>)>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Func(f) => out.push((f, module)),
            StmtKind::Module(m) => collect_funcs(&m.members, Some(&m.name), out),
            StmtKind::Namespace(n) => collect_funcs(&n.members, None, out),
            _ => {}
        }
    }
}

fn collect_globals(stmts: &[Stmt], out: &mut Vec<String>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Dim(d) if d.is_global => out.push(d.qname.clone()),
            StmtKind::Module(m) => collect_globals(&m.members, out),
            StmtKind::Namespace(n) => collect_globals(&n.members, out),
            StmtKind::Class(c) => {
                for m in &c.members {
                    if let MemberKind::Field(f) | MemberKind::Property(f) = &m.kind {
                        if m.shared || f.is_const {
                            out.push(format!("{}::{}", c.name.to_lowercase(), f.name.to_lowercase()));
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

impl Compiler {
    // ---------------------------------------------------------------- emit helpers
    fn emit(&mut self, op: Op) -> usize {
        self.f.code.push(op);
        self.f.lines.push(self.f.line);
        self.f.code.len() - 1
    }
    fn here(&self) -> u32 {
        self.f.code.len() as u32
    }
    fn patch(&mut self, at: usize, target: u32) {
        set_target(&mut self.f.code[at], target);
    }
    fn patch_here(&mut self, at: usize) {
        let h = self.here();
        self.patch(at, h);
    }
    fn konst(&mut self, c: Const) -> u32 {
        let key = format!("{:?}", c);
        if let Some(i) = self.const_map.get(&key) {
            return *i;
        }
        let i = self.bc.consts.len() as u32;
        self.bc.consts.push(c);
        self.const_map.insert(key, i);
        i
    }
    fn emit_const(&mut self, c: Const) {
        let i = self.konst(c);
        self.emit(Op::Const(i));
    }
    fn name(&mut self, n: &str) -> u32 {
        if let Some(i) = self.name_map.get(n) {
            return *i;
        }
        let i = self.bc.names.len() as u32;
        self.bc.names.push(n.to_string());
        self.name_map.insert(n.to_string(), i);
        i
    }

    // ---------------------------------------------------------------- scopes
    fn push_scope(&mut self) {
        self.f.scopes.push(HashMap::new());
    }
    fn pop_scope(&mut self) {
        self.f.scopes.pop();
    }
    fn new_slot(&mut self) -> u32 {
        let s = self.f.nlocals;
        self.f.nlocals += 1;
        s
    }
    fn declare(&mut self, name: &str) -> u32 {
        let s = self.new_slot();
        self.f.scopes.last_mut().unwrap().insert(name.to_lowercase(), s);
        s
    }
    fn local(&self, name: &str) -> u32 {
        let l = name.to_lowercase();
        for sc in self.f.scopes.iter().rev() {
            if let Some(s) = sc.get(&l) {
                return *s;
            }
        }
        panic!("internal error: unresolved local '{}'", name);
    }

    // ---------------------------------------------------------------- statements
    fn block(&mut self, stmts: &[Stmt]) {
        self.push_scope();
        self.block_noscope(stmts);
        self.pop_scope();
    }
    fn block_noscope(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        self.f.line = s.span.line;
        match &s.kind {
            StmtKind::Dim(d) => self.dim(d),
            StmtKind::Assign { target, value, .. } => self.assign(target, value),
            StmtKind::Expr(e) => {
                self.expr(e);
                self.emit(Op::Pop);
            }
            StmtKind::Print(args) => {
                for a in args {
                    self.expr(a);
                }
                self.emit(Op::Print(args.len() as u32));
            }
            StmtKind::If { branches, else_body } => {
                let mut ends = Vec::new();
                for (cond, body) in branches {
                    self.expr(cond);
                    let jf = self.emit(Op::JumpIfFalse(0));
                    self.block(body);
                    ends.push(self.emit(Op::Jump(0)));
                    self.patch_here(jf);
                }
                if let Some(eb) = else_body {
                    self.block(eb);
                }
                for e in ends {
                    self.patch_here(e);
                }
            }
            StmtKind::Select(sel) => self.select(sel),
            StmtKind::For(f) => self.for_stmt(f),
            StmtKind::ForEach(f) => self.foreach_stmt(f),
            StmtKind::While { cond, body } => {
                let top = self.here();
                self.expr(cond);
                let jf = self.emit(Op::JumpIfFalse(0));
                self.f.ctrl.push(Ctrl::Loop { kind: LoopKind::While, breaks: vec![], continues: vec![] });
                self.block(body);
                self.emit(Op::Jump(top));
                self.end_loop(Some(top), jf);
            }
            StmtKind::Do(d) => self.do_stmt(d),
            StmtKind::Exit(k) => match k {
                ExitKind::For => self.break_loop(LoopKind::For),
                ExitKind::While => self.break_loop(LoopKind::While),
                ExitKind::Do => self.break_loop(LoopKind::Do),
                ExitKind::Function | ExitKind::Sub => self.do_return(None),
            },
            StmtKind::Continue(k) => self.continue_loop(match k {
                LoopKind::For => LoopKind::For,
                LoopKind::While => LoopKind::While,
                LoopKind::Do => LoopKind::Do,
            }),
            StmtKind::Return(v) => self.do_return(v.as_ref()),
            StmtKind::Try(t) => self.try_stmt(t),
            StmtKind::Throw(e) => {
                self.expr(e);
                self.emit(Op::Throw);
            }
            StmtKind::Func(_) | StmtKind::Module(_) | StmtKind::Namespace(_) | StmtKind::Class(_) | StmtKind::Enum(_) => {}
        }
    }

    fn dim(&mut self, d: &DimDecl) {
        match &d.init {
            Some(e) => self.expr(e),
            None => self.emit_const(default_const(&d.resolved)),
        }
        if d.is_global {
            let g = self.global_index[&d.qname];
            self.emit(Op::StoreGlobal(g));
        } else {
            let slot = self.declare(&d.name);
            self.emit(Op::StoreLocal(slot));
        }
    }

    fn assign(&mut self, target: &Expr, value: &Expr) {
        match &target.kind {
            ExprKind::Ident(n) => {
                self.expr(value);
                let s = self.local(n);
                self.emit(Op::StoreLocal(s));
            }
            ExprKind::Global(k) => {
                self.expr(value);
                let g = self.global_index[k];
                self.emit(Op::StoreGlobal(g));
            }
            ExprKind::Index(obj, idx) => {
                self.expr(obj);
                self.expr(idx);
                self.expr(value);
                self.emit(Op::StoreIndex);
            }
            ExprKind::Prop(obj, name, _) => {
                self.expr(obj);
                self.expr(value);
                let n = self.name(name);
                self.emit(Op::SetProp(n));
            }
            _ => panic!("internal error: bad assignment target"),
        }
    }

    fn select(&mut self, sel: &SelectStmt) {
        self.push_scope();
        let tmp = self.new_slot();
        self.expr(&sel.subject);
        self.emit(Op::StoreLocal(tmp));
        let mut ends = Vec::new();
        for c in &sel.cases {
            let mut to_body = Vec::new();
            for it in &c.items {
                match it {
                    CaseItem::Value(e) => {
                        self.emit(Op::LoadLocal(tmp));
                        self.expr(e);
                        self.emit(Op::Eq);
                        to_body.push(self.emit(Op::JumpIfTrue(0)));
                    }
                    CaseItem::Range(a, b) => {
                        self.emit(Op::LoadLocal(tmp));
                        self.expr(a);
                        self.emit(Op::Ge);
                        let skip = self.emit(Op::JumpIfFalse(0));
                        self.emit(Op::LoadLocal(tmp));
                        self.expr(b);
                        self.emit(Op::Le);
                        to_body.push(self.emit(Op::JumpIfTrue(0)));
                        self.patch_here(skip);
                    }
                    CaseItem::Is(op, e) => {
                        self.emit(Op::LoadLocal(tmp));
                        self.expr(e);
                        self.emit(match op {
                            BinOp::Eq => Op::Eq,
                            BinOp::Ne => Op::Ne,
                            BinOp::Lt => Op::Lt,
                            BinOp::Le => Op::Le,
                            BinOp::Gt => Op::Gt,
                            _ => Op::Ge,
                        });
                        to_body.push(self.emit(Op::JumpIfTrue(0)));
                    }
                }
            }
            let next = self.emit(Op::Jump(0));
            for t in to_body {
                self.patch_here(t);
            }
            self.block(&c.body);
            ends.push(self.emit(Op::Jump(0)));
            self.patch_here(next);
        }
        if let Some(eb) = &sel.else_body {
            self.block(eb);
        }
        for e in ends {
            self.patch_here(e);
        }
        self.pop_scope();
    }

    fn end_loop(&mut self, continue_target: Option<u32>, exit_jump: usize) {
        // `exit_jump` is the conditional jump taken when the loop finishes normally
        self.patch_here(exit_jump);
        if let Some(Ctrl::Loop { breaks, continues, .. }) = self.f.ctrl.pop() {
            let here = self.here();
            for b in breaks {
                self.patch(b, here);
            }
            if let Some(t) = continue_target {
                for c in continues {
                    self.patch(c, t);
                }
            }
        }
    }

    fn for_stmt(&mut self, f: &ForStmt) {
        self.push_scope();
        let var = self.declare(&f.var);
        let end_s = self.new_slot();
        let step_s = self.new_slot();
        self.expr(&f.start);
        self.emit(Op::StoreLocal(var));
        self.expr(&f.end);
        self.emit(Op::StoreLocal(end_s));
        match &f.step {
            Some(s) => self.expr(s),
            None => {
                let c = match f.resolved {
                    Ty::Double | Ty::Single => Const::Double(1.0),
                    Ty::Long => Const::Long(1),
                    _ => Const::Int(1),
                };
                self.emit_const(c);
            }
        }
        self.emit(Op::StoreLocal(step_s));
        let top = self.here();
        self.emit(Op::LoadLocal(var));
        self.emit(Op::LoadLocal(end_s));
        self.emit(Op::LoadLocal(step_s));
        self.emit(Op::ForTest);
        let jf = self.emit(Op::JumpIfFalse(0));
        self.f.ctrl.push(Ctrl::Loop { kind: LoopKind::For, breaks: vec![], continues: vec![] });
        self.block(&f.body);
        let cont = self.here();
        self.emit(Op::LoadLocal(var));
        self.emit(Op::LoadLocal(step_s));
        self.emit(Op::Add);
        if matches!(f.resolved, Ty::Single) {
            self.emit(Op::Conv(ConvTy::Single));
        }
        self.emit(Op::StoreLocal(var));
        self.emit(Op::Jump(top));
        self.end_loop(Some(cont), jf);
        self.pop_scope();
    }

    fn foreach_stmt(&mut self, f: &ForEachStmt) {
        self.push_scope();
        let it = self.new_slot();
        let var = self.declare(&f.var);
        self.expr(&f.iter);
        self.emit(Op::IterInit);
        self.emit(Op::StoreLocal(it));
        let top = self.here();
        let next = self.emit(Op::IterNext(it, 0));
        self.emit(Op::StoreLocal(var));
        self.f.ctrl.push(Ctrl::Loop { kind: LoopKind::For, breaks: vec![], continues: vec![] });
        self.block(&f.body);
        self.emit(Op::Jump(top));
        self.end_loop(Some(top), next);
        self.pop_scope();
    }

    fn do_stmt(&mut self, d: &DoStmt) {
        let top = self.here();
        let mut exit_jump = None;
        if d.at_start {
            if let Some(c) = &d.cond {
                self.expr(c);
                exit_jump = Some(self.emit(if d.until { Op::JumpIfTrue(0) } else { Op::JumpIfFalse(0) }));
            }
        }
        self.f.ctrl.push(Ctrl::Loop { kind: LoopKind::Do, breaks: vec![], continues: vec![] });
        self.block(&d.body);
        if d.at_start || d.cond.is_none() {
            self.emit(Op::Jump(top));
            match exit_jump {
                Some(j) => self.end_loop(Some(top), j),
                None => {
                    let dummy = self.emit(Op::Jump(0));
                    // `Do ... Loop` forever: the dummy jump is never reached but keeps end_loop uniform
                    self.end_loop(Some(top), dummy);
                }
            }
        } else {
            // Loop While/Until cond: continue jumps to the condition
            let cond_at = self.here();
            let c = d.cond.as_ref().unwrap();
            self.expr(c);
            // repeat while cond (or until cond false)
            self.emit(if d.until { Op::JumpIfFalse(top) } else { Op::JumpIfTrue(top) });
            let end_marker = self.emit(Op::Jump(0));
            self.end_loop(Some(cond_at), end_marker);
        }
    }

    fn break_loop(&mut self, kind: LoopKind) {
        let idx = self.f.ctrl.iter().rposition(|c| matches!(c, Ctrl::Loop { kind: k, .. } if *k == kind)).expect("checked by semantic analysis");
        self.unwind(idx + 1);
        let j = self.emit(Op::Jump(0));
        if let Ctrl::Loop { breaks, .. } = &mut self.f.ctrl[idx] {
            breaks.push(j);
        }
    }

    fn continue_loop(&mut self, kind: LoopKind) {
        let idx = self.f.ctrl.iter().rposition(|c| matches!(c, Ctrl::Loop { kind: k, .. } if *k == kind)).expect("checked by semantic analysis");
        self.unwind(idx + 1);
        let j = self.emit(Op::Jump(0));
        if let Ctrl::Loop { continues, .. } = &mut self.f.ctrl[idx] {
            continues.push(j);
        }
    }

    /// Leave all try-regions at ctrl index >= `down_to`, running their finally blocks.
    fn unwind(&mut self, down_to: usize) {
        let mut i = self.f.ctrl.len();
        while i > down_to {
            i -= 1;
            if matches!(self.f.ctrl[i], Ctrl::Try { .. }) {
                self.emit(Op::TryEnd);
                let saved = self.f.ctrl.split_off(i);
                let fin = match &saved[0] {
                    Ctrl::Try { finally } => finally.clone(),
                    _ => None,
                };
                if let Some(f) = fin {
                    self.block(&f);
                }
                self.f.ctrl.extend(saved);
            }
        }
    }

    fn do_return(&mut self, v: Option<&Expr>) {
        match v {
            Some(e) => self.expr(e),
            None => {
                if self.f.is_sub {
                    self.emit(Op::Nothing);
                } else {
                    let c = default_const(&self.f.ret_ty.clone());
                    self.emit_const(c);
                }
            }
        }
        self.unwind(0);
        self.emit(Op::Return);
    }

    fn try_stmt(&mut self, t: &TryStmt) {
        let has_finally = t.finally.is_some();
        let mut outer_handler = None;
        if has_finally {
            outer_handler = Some(self.emit(Op::TryBegin(0)));
            self.f.ctrl.push(Ctrl::Try { finally: t.finally.clone() });
        }
        // inner protected region with catch clauses
        if t.catches.is_empty() {
            self.block(&t.body);
        } else {
            let begin = self.emit(Op::TryBegin(0));
            self.f.ctrl.push(Ctrl::Try { finally: None });
            self.block(&t.body);
            self.f.ctrl.pop();
            self.emit(Op::TryEnd);
            let skip = self.emit(Op::Jump(0));
            self.patch_here(begin);
            // exception value is on the stack
            let mut ends = Vec::new();
            for c in &t.catches {
                let mut next = None;
                let is_all = c.ty.as_ref().map_or(true, |tr| tr.name.eq_ignore_ascii_case("Exception"));
                if !is_all {
                    self.emit(Op::Dup);
                    let n = self.name(&c.ty.as_ref().unwrap().name);
                    self.emit(Op::ExcIsA(n));
                    next = Some(self.emit(Op::JumpIfFalse(0)));
                }
                self.push_scope();
                match &c.var {
                    Some(v) => {
                        let slot = self.declare(v);
                        self.emit(Op::StoreLocal(slot));
                    }
                    None => {
                        self.emit(Op::Pop);
                    }
                }
                self.block_noscope(&c.body);
                self.pop_scope();
                ends.push(self.emit(Op::Jump(0)));
                if let Some(n) = next {
                    self.patch_here(n);
                }
            }
            // no clause matched: rethrow
            self.emit(Op::Throw);
            for e in ends {
                self.patch_here(e);
            }
            self.patch_here(skip);
        }
        if has_finally {
            self.f.ctrl.pop();
            self.emit(Op::TryEnd);
            let fin = t.finally.as_ref().unwrap();
            self.block(fin);
            let over = self.emit(Op::Jump(0));
            self.patch_here(outer_handler.unwrap());
            // exception pending on the stack: run finally, then rethrow
            self.block(fin);
            self.emit(Op::Throw);
            self.patch_here(over);
        }
    }

    // ---------------------------------------------------------------- expressions
    fn expr(&mut self, e: &Expr) {
        self.f.line = e.span.line;
        match &e.kind {
            ExprKind::Int(v) => {
                if e.ty == Ty::Long || *v < i32::MIN as i64 || *v > i32::MAX as i64 {
                    self.emit_const(Const::Long(*v));
                } else {
                    self.emit_const(Const::Int(*v as i32));
                }
            }
            ExprKind::Float(v) => self.emit_const(Const::Double(*v)),
            ExprKind::Str(s) => self.emit_const(Const::Str(s.clone())),
            ExprKind::Char(c) => self.emit_const(Const::Char(*c)),
            ExprKind::Bool(b) => self.emit_const(Const::Bool(*b)),
            ExprKind::Nothing => {
                self.emit(Op::Nothing);
            }
            ExprKind::Interp(parts) => {
                if parts.is_empty() {
                    self.emit_const(Const::Str(String::new()));
                }
                for p in parts {
                    match p {
                        InterpPart::Lit(s) => self.emit_const(Const::Str(s.clone())),
                        InterpPart::Expr(x) => self.expr(x),
                    }
                }
                if parts.len() > 1 {
                    self.emit(Op::ConcatN(parts.len() as u32));
                } else if let Some(InterpPart::Expr(_)) = parts.first() {
                    self.emit(Op::ConcatN(1));
                }
            }
            ExprKind::Ident(n) => {
                let s = self.local(n);
                self.emit(Op::LoadLocal(s));
            }
            ExprKind::Global(k) => {
                let g = self.global_index[k];
                self.emit(Op::LoadGlobal(g));
            }
            ExprKind::Static(n) => {
                let ni = self.name(n);
                self.emit(Op::CallBuiltin(ni, 0));
            }
            ExprKind::Unary(op, a) => {
                self.expr(a);
                match op {
                    UnOp::Neg => {
                        self.emit(Op::Neg);
                    }
                    UnOp::Not => {
                        self.emit(Op::Not);
                    }
                    UnOp::Plus => {}
                }
            }
            ExprKind::Binary(op, a, b) => self.binary(*op, a, b),
            ExprKind::Convert(a, ty) => {
                self.expr(a);
                if let Some(c) = conv_of(ty) {
                    self.emit(Op::Conv(c));
                }
            }
            ExprKind::BuiltinCall(name, args) => {
                for a in args {
                    self.expr(a);
                }
                let n = self.name(name);
                self.emit(Op::CallBuiltin(n, args.len() as u32));
            }
            ExprKind::FuncCall(q, args) => {
                for a in args {
                    self.expr(a);
                }
                let f = self.func_index[q];
                self.emit(Op::Call(f, args.len() as u32));
            }
            ExprKind::Index(o, i) => {
                self.expr(o);
                self.expr(i);
                self.emit(Op::Index);
            }
            ExprKind::Prop(o, name, nullc) => {
                self.expr(o);
                let jn = if *nullc {
                    self.emit(Op::Dup);
                    Some(self.emit(Op::JumpIfNothing(0)))
                } else {
                    None
                };
                let n = self.name(name);
                self.emit(Op::GetProp(n));
                if let Some(j) = jn {
                    self.patch_here(j);
                }
            }
            ExprKind::MethodCall(o, name, args, nullc) => {
                self.expr(o);
                let jn = if *nullc {
                    self.emit(Op::Dup);
                    Some(self.emit(Op::JumpIfNothing(0)))
                } else {
                    None
                };
                for a in args {
                    self.expr(a);
                }
                let n = self.name(name);
                self.emit(Op::CallMethod(n, args.len() as u32));
                if let Some(j) = jn {
                    self.patch_here(j);
                }
            }
            ExprKind::ArrayLit(items) => {
                for i in items {
                    self.expr(i);
                }
                self.emit(Op::MakeArray(items.len() as u32));
            }
            ExprKind::NewObj(name, args) => {
                if let Some(lc) = name.strip_prefix("class:") {
                    let ci = self.class_index[lc];
                    let ctor = self.func_index[&format!("{}::new", lc)];
                    self.emit(Op::NewObject(ci));
                    self.emit(Op::Dup);
                    for a in args {
                        self.expr(a);
                    }
                    self.emit(Op::Call(ctor, args.len() as u32 + 1));
                    self.emit(Op::Pop);
                } else if name == "array" {
                    let elem = match &e.ty {
                        Ty::Array(t) => (**t).clone(),
                        _ => Ty::Unknown,
                    };
                    self.emit_const(default_const(&elem));
                    self.expr(&args[0]);
                    let n = self.name("array");
                    self.emit(Op::NewObj(n, 2));
                } else {
                    for a in args {
                        self.expr(a);
                    }
                    let n = self.name(name);
                    self.emit(Op::NewObj(n, args.len() as u32));
                }
            }
            ExprKind::Member(..) | ExprKind::Call(..) | ExprKind::New(..) => {
                panic!("internal error: unresolved expression reached the code generator")
            }
        }
    }

    fn binary(&mut self, op: BinOp, a: &Expr, b: &Expr) {
        match op {
            BinOp::AndAlso => {
                self.expr(a);
                self.emit(Op::Dup);
                let j = self.emit(Op::JumpIfFalse(0));
                self.emit(Op::Pop);
                self.expr(b);
                self.patch_here(j);
            }
            BinOp::OrElse => {
                self.expr(a);
                self.emit(Op::Dup);
                let j = self.emit(Op::JumpIfTrue(0));
                self.emit(Op::Pop);
                self.expr(b);
                self.patch_here(j);
            }
            BinOp::Coalesce => {
                self.expr(a);
                self.emit(Op::Dup);
                let j = self.emit(Op::JumpIfNotNothing(0));
                self.emit(Op::Pop);
                self.expr(b);
                self.patch_here(j);
            }
            _ => {
                self.expr(a);
                self.expr(b);
                self.emit(match op {
                    BinOp::Add => Op::Add,
                    BinOp::Sub => Op::Sub,
                    BinOp::Mul => Op::Mul,
                    BinOp::Div => Op::Div,
                    BinOp::IntDiv => Op::IntDiv,
                    BinOp::Mod => Op::Mod,
                    BinOp::Pow => Op::Pow,
                    BinOp::Concat => Op::Concat,
                    BinOp::Eq => Op::Eq,
                    BinOp::Ne => Op::Ne,
                    BinOp::Lt => Op::Lt,
                    BinOp::Le => Op::Le,
                    BinOp::Gt => Op::Gt,
                    BinOp::Ge => Op::Ge,
                    BinOp::And => Op::And,
                    BinOp::Or => Op::Or,
                    BinOp::Xor => Op::Xor,
                    _ => unreachable!(),
                });
            }
        }
    }

    fn fall_through(&mut self, is_sub: bool, ret: &Ty) {
        if is_sub {
            self.emit(Op::Nothing);
        } else {
            self.emit_const(default_const(ret));
        }
        self.emit(Op::Return);
    }

    fn finish(&mut self, name: &str, nparams: usize, is_sub: bool, ret_ty: Ty) -> Function {
        let _ = (is_sub, ret_ty);
        let f = std::mem::replace(&mut self.f, FnCtx::new(true, Ty::Unit));
        Function { name: name.to_string(), nparams, nlocals: f.nlocals as usize, code: f.code, lines: f.lines }
    }
}

enum FnSrc<'a> {
    Plain(&'a FuncDecl, Option<&'a str>),
    Method { f: &'a FuncDecl, class: &'a ClassDecl },
    Ctor { f: Option<&'a FuncDecl>, class: &'a ClassDecl },
}

fn collect_classes<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a ClassDecl>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Class(c) => out.push(c),
            StmtKind::Namespace(n) => collect_classes(&n.members, out),
            _ => {}
        }
    }
}

fn base_of<'a>(map: &HashMap<String, &'a ClassDecl>, c: &ClassDecl) -> Option<&'a ClassDecl> {
    c.base.as_ref().and_then(|b| map.get(&b.name.to_lowercase()).copied())
}

fn instance_fields(map: &HashMap<String, &ClassDecl>, c: &ClassDecl, depth: usize) -> Vec<(String, Const)> {
    let mut v = match base_of(map, c) {
        Some(b) if depth < 64 => instance_fields(map, b, depth + 1),
        _ => Vec::new(),
    };
    for m in &c.members {
        if let MemberKind::Field(f) | MemberKind::Property(f) = &m.kind {
            if !m.shared && !f.is_const {
                v.push((f.name.to_lowercase(), default_const(&f.resolved)));
            }
        }
    }
    v
}

fn method_table(map: &HashMap<String, &ClassDecl>, c: &ClassDecl, depth: usize) -> HashMap<String, String> {
    let mut t = match base_of(map, c) {
        Some(b) if depth < 64 => method_table(map, b, depth + 1),
        _ => HashMap::new(),
    };
    for m in &c.members {
        if let MemberKind::Method(f) = &m.kind {
            if !m.shared && m.modifier != MethodMod::MustOverride && !f.name.eq_ignore_ascii_case("new") {
                t.insert(f.name.to_lowercase(), f.qname.clone());
            }
        }
    }
    t
}

fn collect_enums(stmts: &[Stmt], out: &mut Vec<EnumRt>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Enum(d) => {
                let mut next: i64 = 0;
                let mut members = Vec::new();
                for m in &d.members {
                    let v = match &m.value {
                        Some(Expr { kind: ExprKind::Int(v), .. }) => *v,
                        _ => next,
                    };
                    members.push((m.name.clone(), v as i32));
                    next = if d.flags {
                        if v <= 0 { 1 } else { v.saturating_mul(2) }
                    } else {
                        v + 1
                    };
                }
                out.push(EnumRt { name: d.name.to_lowercase(), flags: d.flags, members });
            }
            StmtKind::Namespace(n) => collect_enums(&n.members, out),
            _ => {}
        }
    }
}

/// Compile a checked program to bytecode.
pub fn compile(prog: &Program) -> Bytecode {
    let mut funcs = Vec::new();
    collect_funcs(&prog.body, None, &mut funcs);
    let mut all_classes = Vec::new();
    collect_classes(&prog.body, &mut all_classes);
    let concrete: Vec<&ClassDecl> = all_classes.iter().copied().filter(|c| !c.is_interface).collect();
    let class_map: HashMap<String, &ClassDecl> = concrete.iter().map(|c| (c.name.to_lowercase(), *c)).collect();
    let mut globals = Vec::new();
    collect_globals(&prog.body, &mut globals);

    let mut srcs: Vec<FnSrc> = funcs.iter().map(|(f, m)| FnSrc::Plain(f, *m)).collect();
    for c in &concrete {
        let user_ctor = c.members.iter().find_map(|m| match &m.kind {
            MemberKind::Method(f) if f.name.eq_ignore_ascii_case("new") => Some(f),
            _ => None,
        });
        srcs.push(FnSrc::Ctor { f: user_ctor, class: c });
        for m in &c.members {
            if let MemberKind::Method(f) = &m.kind {
                if !f.name.eq_ignore_ascii_case("new") && m.modifier != MethodMod::MustOverride {
                    srcs.push(FnSrc::Method { f, class: c });
                }
            }
        }
    }

    let mut c = Compiler {
        bc: Bytecode::default(),
        const_map: HashMap::new(),
        name_map: HashMap::new(),
        func_index: HashMap::new(),
        global_index: HashMap::new(),
        class_index: HashMap::new(),
        f: FnCtx::new(true, Ty::Unit),
    };
    for (i, g) in globals.iter().enumerate() {
        c.global_index.insert(g.clone(), i as u32);
    }
    c.bc.global_names = globals;
    collect_enums(&prog.body, &mut c.bc.enums);
    for (i, src) in srcs.iter().enumerate() {
        let q = match src {
            FnSrc::Plain(f, _) => f.qname.clone(),
            FnSrc::Method { f, .. } => f.qname.clone(),
            FnSrc::Ctor { class, .. } => format!("{}::new", class.name.to_lowercase()),
        };
        c.func_index.insert(q, i as u32);
    }
    for (i, cd) in concrete.iter().enumerate() {
        c.class_index.insert(cd.name.to_lowercase(), i as u32);
    }
    // runtime class descriptors
    for cd in &concrete {
        let fields = instance_fields(&class_map, cd, 0);
        let table = method_table(&class_map, cd, 0);
        let methods = table.into_iter().filter_map(|(n, q)| c.func_index.get(&q).map(|i| (n, *i))).collect();
        c.bc.classes.push(ClassRt {
            name: cd.name.clone(),
            field_names: fields.iter().map(|f| f.0.clone()).collect(),
            field_defaults: fields.into_iter().map(|f| f.1).collect(),
            methods,
        });
    }

    let mut compiled = Vec::new();
    for src in &srcs {
        match src {
            FnSrc::Plain(f, module) => {
                c.f = FnCtx::new(f.is_sub, f.ret_ty.clone());
                c.f.line = f.span.line;
                for p in &f.params {
                    c.declare(&p.name);
                }
                c.block_noscope(&f.body);
                c.fall_through(f.is_sub, &f.ret_ty);
                let display = match module {
                    Some(m) => format!("{}.{}", m, f.name),
                    None => f.name.clone(),
                };
                compiled.push(c.finish(&display, f.params.len(), f.is_sub, f.ret_ty.clone()));
            }
            FnSrc::Method { f, class } => {
                c.f = FnCtx::new(f.is_sub, f.ret_ty.clone());
                c.f.line = f.span.line;
                let shared = class.members.iter().any(|m| matches!(&m.kind, MemberKind::Method(g) if std::ptr::eq(g, *f)) && m.shared);
                let mut np = f.params.len();
                if !shared {
                    c.declare("me");
                    np += 1;
                }
                for p in &f.params {
                    c.declare(&p.name);
                }
                c.block_noscope(&f.body);
                c.fall_through(f.is_sub, &f.ret_ty);
                compiled.push(c.finish(&format!("{}.{}", class.name, f.name), np, f.is_sub, f.ret_ty.clone()));
            }
            FnSrc::Ctor { f, class } => {
                c.f = FnCtx::new(true, Ty::Unit);
                c.f.line = f.map_or(class.span.line, |f| f.span.line);
                c.declare("me");
                let mut np = 1;
                if let Some(f) = f {
                    for p in &f.params {
                        c.declare(&p.name);
                    }
                    np += f.params.len();
                }
                let body: &[Stmt] = f.map_or(&[][..], |f| &f.body[..]);
                let explicit = matches!(body.first().map(|s| &s.kind), Some(StmtKind::Expr(Expr { kind: ExprKind::FuncCall(q, a), .. }))
                    if q.ends_with("::new") && matches!(a.first().map(|x| &x.kind), Some(ExprKind::Ident(n)) if n.eq_ignore_ascii_case("me")));
                if explicit {
                    c.stmt(&body[0]);
                } else if let Some(b) = base_of(&class_map, class) {
                    let bi = c.func_index[&format!("{}::new", b.name.to_lowercase())];
                    c.emit(Op::LoadLocal(0));
                    c.emit(Op::Call(bi, 1));
                    c.emit(Op::Pop);
                }
                for m in &class.members {
                    if let MemberKind::Field(fd) | MemberKind::Property(fd) = &m.kind {
                        if let (false, false, Some(init)) = (m.shared, fd.is_const, &fd.init) {
                            c.f.line = init.span.line;
                            c.emit(Op::LoadLocal(0));
                            c.expr(init);
                            let n = c.name(&fd.name.to_lowercase());
                            c.emit(Op::SetProp(n));
                        }
                    }
                }
                c.block_noscope(if explicit { &body[1..] } else { body });
                c.fall_through(true, &Ty::Unit);
                compiled.push(c.finish(&format!("{}.New", class.name), np, true, Ty::Unit));
            }
        }
    }
    // top-level chunk
    c.f = FnCtx::new(true, Ty::Unit);
    fn module_inits(c: &mut Compiler, stmts: &[Stmt]) {
        for s in stmts {
            match &s.kind {
                StmtKind::Module(m) => {
                    for mem in &m.members {
                        if let StmtKind::Dim(d) = &mem.kind {
                            c.f.line = mem.span.line;
                            c.dim(d);
                        }
                    }
                }
                StmtKind::Class(cd) => {
                    for m in &cd.members {
                        if let MemberKind::Field(f) | MemberKind::Property(f) = &m.kind {
                            if m.shared || f.is_const {
                                c.f.line = f.name_span.line;
                                match &f.init {
                                    Some(e) => c.expr(e),
                                    None => c.emit_const(default_const(&f.resolved)),
                                }
                                let g = c.global_index[&format!("{}::{}", cd.name.to_lowercase(), f.name.to_lowercase())];
                                c.emit(Op::StoreGlobal(g));
                            }
                        }
                    }
                }
                StmtKind::Namespace(n) => module_inits(c, &n.members),
                _ => {}
            }
        }
    }
    module_inits(&mut c, &prog.body);
    fn top_level(c: &mut Compiler, stmts: &[Stmt]) {
        for s in stmts {
            match &s.kind {
                StmtKind::Func(_) | StmtKind::Module(_) | StmtKind::Class(_) | StmtKind::Enum(_) => {}
                StmtKind::Namespace(n) => top_level(c, &n.members),
                _ => c.stmt(s),
            }
        }
    }
    top_level(&mut c, &prog.body);
    if let Some(entry) = &prog.entry {
        let idx = c.func_index[entry];
        c.emit(Op::Call(idx, 0));
        c.emit(Op::Pop);
    }
    c.emit(Op::Nothing);
    c.emit(Op::Return);
    let main = c.finish("<main>", 0, true, Ty::Unit);
    compiled.push(main);
    c.bc.main = compiled.len() - 1;
    c.bc.functions = compiled;
    c.bc
}
