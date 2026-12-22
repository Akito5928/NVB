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
    scopes: Vec<HashMap<String, (u32, bool)>>,
    /// names of locals that lambdas capture (stored in shared cells)
    boxed: std::collections::HashSet<String>,
    pending_box: Vec<u32>,
    nlocals: u32,
    ctrl: Vec<Ctrl>,
    line: u32,
    is_sub: bool,
    ret_ty: Ty,
}

impl FnCtx {
    fn new(is_sub: bool, ret_ty: Ty) -> Self {
        FnCtx { code: Vec::new(), lines: Vec::new(), scopes: vec![HashMap::new()], boxed: Default::default(), pending_box: Vec::new(), nlocals: 0, ctrl: Vec::new(), line: 0, is_sub, ret_ty }
    }
}

struct Compiler {
    bc: Bytecode,
    const_map: HashMap<String, u32>,
    name_map: HashMap<String, u32>,
    func_index: HashMap<String, u32>,
    global_index: HashMap<String, u32>,
    class_index: HashMap<String, u32>,
    async_set: std::collections::HashSet<String>,
    extras: Vec<Function>,
    n_srcs: usize,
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
        Ty::DateTime => Const::DateTime(-62_135_596_800_000_000),
        Ty::TimeSpan => Const::TimeSpan(0),
        Ty::Char => Const::Char('\0'),
        Ty::String => Const::Str(String::new()),
        _ => Const::Nothing,
    }
}

fn collect_funcs<'a>(stmts: &'a [Stmt], module: Option<&'a str>, out: &mut Vec<(&'a FuncDecl, Option<&'a str>)>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Func(f) if f.type_params.is_empty() => out.push((f, module)),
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
            StmtKind::Class(c) if c.type_params.is_empty() => {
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
    /// Declare a local; returns (slot, boxed).
    fn declare(&mut self, name: &str) -> (u32, bool) {
        let s = self.new_slot();
        let l = name.to_lowercase();
        let boxed = self.f.boxed.contains(&l);
        self.f.scopes.last_mut().unwrap().insert(l, (s, boxed));
        (s, boxed)
    }
    /// Declare a parameter: boxed parameters are wrapped in a cell by the function prologue.
    fn declare_param(&mut self, name: &str) {
        let (s, boxed) = self.declare(name);
        if boxed {
            self.f.pending_box.push(s);
        }
    }
    fn flush_param_boxes(&mut self) {
        let slots = std::mem::take(&mut self.f.pending_box);
        for s in slots {
            self.emit(Op::LoadLocal(s));
            self.emit(Op::MakeCell);
            self.emit(Op::StoreLocal(s));
        }
    }
    fn try_local(&self, name: &str) -> Option<(u32, bool)> {
        let l = name.to_lowercase();
        for sc in self.f.scopes.iter().rev() {
            if let Some(s) = sc.get(&l) {
                return Some(*s);
            }
        }
        None
    }
    fn local(&self, name: &str) -> (u32, bool) {
        self.try_local(name).unwrap_or_else(|| panic!("internal error: unresolved local '{}'", name))
    }
    fn load_var(&mut self, name: &str) {
        let (s, boxed) = self.local(name);
        self.emit(if boxed { Op::LoadCell(s) } else { Op::LoadLocal(s) });
    }
    fn store_var(&mut self, name: &str) {
        let (s, boxed) = self.local(name);
        self.emit(if boxed { Op::StoreCell(s) } else { Op::StoreLocal(s) });
    }
    /// Initialise a freshly declared local from the value on the stack.
    fn store_new(&mut self, slot: u32, boxed: bool) {
        if boxed {
            self.emit(Op::MakeCell);
        }
        self.emit(Op::StoreLocal(slot));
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
            StmtKind::Using(u) => {
                self.push_scope();
                self.dim(&u.decl);
                let dispose = Stmt {
                    kind: StmtKind::Expr(Expr {
                        kind: ExprKind::MethodCall(Box::new(Expr { kind: ExprKind::Ident(u.decl.name.clone()), span: s.span, ty: u.decl.resolved.clone() }), "dispose".to_string(), vec![], true),
                        span: s.span,
                        ty: Ty::Unit,
                    }),
                    span: s.span,
                };
                let t = TryStmt { body: u.body.clone(), catches: vec![], finally: Some(vec![dispose]) };
                self.try_stmt(&t);
                self.pop_scope();
            }
            StmtKind::Throw(e) => {
                self.expr(e);
                self.emit(Op::Throw);
            }
            StmtKind::Func(_) | StmtKind::Module(_) | StmtKind::Namespace(_) | StmtKind::Class(_) | StmtKind::Enum(_) | StmtKind::Delegate(_) => {}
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
            let (slot, boxed) = self.declare(&d.name);
            self.store_new(slot, boxed);
        }
    }

    fn assign(&mut self, target: &Expr, value: &Expr) {
        match &target.kind {
            ExprKind::Ident(n) => {
                self.expr(value);
                self.store_var(n);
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
        let (var, var_boxed) = self.declare(&f.var);
        let end_s = self.new_slot();
        let step_s = self.new_slot();
        self.expr(&f.start);
        self.store_new(var, var_boxed);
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
        self.load_var(&f.var);
        self.emit(Op::LoadLocal(end_s));
        self.emit(Op::LoadLocal(step_s));
        self.emit(Op::ForTest);
        let jf = self.emit(Op::JumpIfFalse(0));
        self.f.ctrl.push(Ctrl::Loop { kind: LoopKind::For, breaks: vec![], continues: vec![] });
        self.block(&f.body);
        let cont = self.here();
        self.load_var(&f.var);
        self.emit(Op::LoadLocal(step_s));
        self.emit(Op::Add);
        if matches!(f.resolved, Ty::Single) {
            self.emit(Op::Conv(ConvTy::Single));
        }
        self.store_var(&f.var);
        self.emit(Op::Jump(top));
        self.end_loop(Some(cont), jf);
        self.pop_scope();
    }

    fn foreach_stmt(&mut self, f: &ForEachStmt) {
        self.push_scope();
        let it = self.new_slot();
        let (var, var_boxed) = self.declare(&f.var);
        self.expr(&f.iter);
        self.emit(Op::IterInit);
        self.emit(Op::StoreLocal(it));
        let top = self.here();
        let next = self.emit(Op::IterNext(it, 0));
        self.store_new(var, var_boxed);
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
                        let (slot, boxed) = self.declare(v);
                        self.store_new(slot, boxed);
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
            ExprKind::Ident(n) => self.load_var(n),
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
                if self.async_set.contains(q) {
                    self.emit(Op::CallAsync(f, args.len() as u32));
                } else {
                    self.emit(Op::Call(f, args.len() as u32));
                }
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
            ExprKind::CallValue(callee, args) => {
                self.expr(callee);
                for a in args {
                    self.expr(a);
                }
                self.emit(Op::CallValue(args.len() as u32));
            }
            ExprKind::Lambda(l) => self.lambda(l),
            ExprKind::Member(..) | ExprKind::Call(..) | ExprKind::New(..) | ExprKind::TypeOf(..) | ExprKind::Cast(..) | ExprKind::Await(..) => {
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

    fn lambda(&mut self, l: &LambdaDecl) {
        let mut caps: Vec<String> = free_vars(l).into_iter().filter(|n| self.try_local(n).is_some()).collect();
        caps.sort();
        let idx = self.n_srcs + self.extras.len();
        self.extras.push(Function { name: "<lambda>".into(), nparams: 0, nlocals: 0, code: vec![], lines: vec![] });
        let saved = std::mem::replace(&mut self.f, FnCtx::new(l.is_sub, l.ret_ty.clone()));
        self.f.line = l.span.line;
        self.f.boxed = boxed_of(&l.body, &[]);
        for n in &caps {
            // captured variables arrive as cells
            let s = self.new_slot();
            self.f.scopes.last_mut().unwrap().insert(n.clone(), (s, true));
        }
        for p in &l.params {
            self.declare_param(&p.name);
        }
        self.flush_param_boxes();
        self.block_noscope(&l.body);
        self.fall_through(l.is_sub, &l.ret_ty);
        let nparams = caps.len() + l.params.len();
        let func = self.finish("<lambda>", nparams, l.is_sub, l.ret_ty.clone());
        self.f = saved;
        self.extras[idx - self.n_srcs] = func;
        for n in &caps {
            let (s, _) = self.local(n);
            self.emit(Op::LoadLocal(s));
        }
        self.emit(Op::MakeClosure(idx as u32, caps.len() as u32));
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

/// Free-variable analysis for lambdas.
struct Scan<'a> {
    used: std::collections::HashSet<String>,
    declared: std::collections::HashSet<String>,
    lambdas: Vec<&'a LambdaDecl>,
    descend: bool,
}

impl<'a> Scan<'a> {
    fn new(descend: bool) -> Self {
        Scan { used: Default::default(), declared: Default::default(), lambdas: Vec::new(), descend }
    }
    fn stmts(&mut self, ss: &'a [Stmt]) {
        for s in ss {
            self.stmt(s);
        }
    }
    fn stmt(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Dim(d) => {
                self.declared.insert(d.name.to_lowercase());
                if let Some(i) = &d.init {
                    self.expr(i);
                }
            }
            StmtKind::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            StmtKind::Expr(e) | StmtKind::Throw(e) => self.expr(e),
            StmtKind::Print(a) => a.iter().for_each(|e| self.expr(e)),
            StmtKind::If { branches, else_body } => {
                for (c, b) in branches {
                    self.expr(c);
                    self.stmts(b);
                }
                if let Some(b) = else_body {
                    self.stmts(b);
                }
            }
            StmtKind::Select(sel) => {
                self.expr(&sel.subject);
                for c in &sel.cases {
                    for it in &c.items {
                        match it {
                            CaseItem::Value(e) | CaseItem::Is(_, e) => self.expr(e),
                            CaseItem::Range(a, b) => {
                                self.expr(a);
                                self.expr(b);
                            }
                        }
                    }
                    self.stmts(&c.body);
                }
                if let Some(b) = &sel.else_body {
                    self.stmts(b);
                }
            }
            StmtKind::For(f) => {
                self.declared.insert(f.var.to_lowercase());
                self.expr(&f.start);
                self.expr(&f.end);
                if let Some(st) = &f.step {
                    self.expr(st);
                }
                self.stmts(&f.body);
            }
            StmtKind::ForEach(f) => {
                self.declared.insert(f.var.to_lowercase());
                self.expr(&f.iter);
                self.stmts(&f.body);
            }
            StmtKind::While { cond, body } => {
                self.expr(cond);
                self.stmts(body);
            }
            StmtKind::Do(d) => {
                if let Some(c) = &d.cond {
                    self.expr(c);
                }
                self.stmts(&d.body);
            }
            StmtKind::Return(v) => {
                if let Some(e) = v {
                    self.expr(e);
                }
            }
            StmtKind::Using(u) => {
                self.declared.insert(u.decl.name.to_lowercase());
                if let Some(i) = &u.decl.init {
                    self.expr(i);
                }
                self.stmts(&u.body);
            }
            StmtKind::Try(t) => {
                self.stmts(&t.body);
                for c in &t.catches {
                    if let Some(v) = &c.var {
                        self.declared.insert(v.to_lowercase());
                    }
                    self.stmts(&c.body);
                }
                if let Some(f) = &t.finally {
                    self.stmts(f);
                }
            }
            StmtKind::Namespace(n) => self.stmts(&n.members),
            _ => {}
        }
    }
    fn expr(&mut self, e: &'a Expr) {
        match &e.kind {
            ExprKind::Ident(n) => {
                self.used.insert(n.to_lowercase());
            }
            ExprKind::Interp(parts) => {
                for p in parts {
                    if let InterpPart::Expr(x) = p {
                        self.expr(x);
                    }
                }
            }
            ExprKind::Unary(_, a) | ExprKind::Convert(a, _) | ExprKind::Member(a, _, _) | ExprKind::Prop(a, _, _) => self.expr(a),
            ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Call(c, args) => {
                self.expr(c);
                args.iter().for_each(|a| self.expr(&a.value));
            }
            ExprKind::New(_, args) => args.iter().for_each(|a| self.expr(&a.value)),
            ExprKind::ArrayLit(v) | ExprKind::BuiltinCall(_, v) | ExprKind::FuncCall(_, v) | ExprKind::NewObj(_, v) => v.iter().for_each(|x| self.expr(x)),
            ExprKind::MethodCall(o, _, args, _) | ExprKind::CallValue(o, args) => {
                self.expr(o);
                args.iter().for_each(|x| self.expr(x));
            }
            ExprKind::Lambda(l) => {
                if self.descend {
                    for p in &l.params {
                        self.declared.insert(p.name.to_lowercase());
                    }
                    self.stmts(&l.body);
                } else {
                    self.lambdas.push(l);
                }
            }
            _ => {}
        }
    }
}

/// Names a lambda uses from its enclosing function.
fn free_vars(l: &LambdaDecl) -> Vec<String> {
    let mut sc = Scan::new(true);
    for p in &l.params {
        sc.declared.insert(p.name.to_lowercase());
    }
    sc.stmts(&l.body);
    sc.used.difference(&sc.declared).cloned().collect()
}

/// Locals of a function body that are captured by lambdas (and so live in shared cells).
fn boxed_of(body: &[Stmt], extra_exprs: &[&Expr]) -> std::collections::HashSet<String> {
    let mut sc = Scan::new(false);
    sc.stmts(body);
    for e in extra_exprs {
        sc.expr(e);
    }
    let mut out = std::collections::HashSet::new();
    for l in sc.lambdas.clone() {
        out.extend(free_vars(l));
    }
    out
}

enum FnSrc<'a> {
    Plain(&'a FuncDecl, Option<&'a str>),
    Method { f: &'a FuncDecl, class: &'a ClassDecl },
    Ctor { f: Option<&'a FuncDecl>, class: &'a ClassDecl },
}

fn collect_classes<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a ClassDecl>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Class(c) if c.type_params.is_empty() => out.push(c),
            StmtKind::Namespace(n) => collect_classes(&n.members, out),
            _ => {}
        }
    }
}

fn typeref_key(t: &TypeRef) -> String {
    let mut s = t.name.to_lowercase();
    if !t.args.is_empty() {
        let parts: Vec<String> = t.args.iter().map(typeref_display).collect();
        s = format!("{}<{}>", s, parts.join(", ").to_lowercase());
    }
    s
}

fn typeref_display(t: &TypeRef) -> String {
    let mut s = t.name.clone();
    if !t.args.is_empty() {
        let parts: Vec<String> = t.args.iter().map(typeref_display).collect();
        s = format!("{}<{}>", s, parts.join(", "));
    }
    if t.nullable {
        s.push('?');
    }
    s
}

fn ancestors_of(all: &HashMap<String, &ClassDecl>, c: &ClassDecl) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let push_refs = |c: &ClassDecl, stack: &mut Vec<String>| {
        if let Some(b) = &c.base {
            stack.push(typeref_key(b));
        }
        for i in &c.implements {
            stack.push(typeref_key(i));
        }
    };
    push_refs(c, &mut stack);
    while let Some(k) = stack.pop() {
        if out.contains(&k) {
            continue;
        }
        out.push(k.clone());
        if let Some(d) = all.get(&k) {
            push_refs(d, &mut stack);
        }
    }
    out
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
    let all_map: HashMap<String, &ClassDecl> = all_classes.iter().filter(|c| c.type_params.is_empty()).map(|c| (c.name.to_lowercase(), *c)).collect();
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
        async_set: funcs.iter().filter(|(f, _)| f.is_async && !f.is_sub).map(|(f, _)| f.qname.clone()).collect(),
        extras: Vec::new(),
        n_srcs: srcs.len(),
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
            ancestors: ancestors_of(&all_map, cd),
            methods,
        });
    }

    let mut compiled = Vec::new();
    for src in &srcs {
        match src {
            FnSrc::Plain(f, module) => {
                c.f = FnCtx::new(f.is_sub, f.ret_ty.clone());
                c.f.line = f.span.line;
                c.f.boxed = boxed_of(&f.body, &[]);
                for p in &f.params {
                    c.declare_param(&p.name);
                }
                c.flush_param_boxes();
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
                c.f.boxed = boxed_of(&f.body, &[]);
                if !shared {
                    c.declare_param("me");
                    np += 1;
                }
                for p in &f.params {
                    c.declare_param(&p.name);
                }
                c.flush_param_boxes();
                c.block_noscope(&f.body);
                c.fall_through(f.is_sub, &f.ret_ty);
                compiled.push(c.finish(&format!("{}.{}", class.name, f.name), np, f.is_sub, f.ret_ty.clone()));
            }
            FnSrc::Ctor { f, class } => {
                c.f = FnCtx::new(true, Ty::Unit);
                c.f.line = f.map_or(class.span.line, |f| f.span.line);
                let inits: Vec<&Expr> = class.members.iter().filter_map(|m| match &m.kind {
                    MemberKind::Field(fd) | MemberKind::Property(fd) if !m.shared && !fd.is_const => fd.init.as_ref(),
                    _ => None,
                }).collect();
                c.f.boxed = boxed_of(f.map_or(&[][..], |f| &f.body[..]), &inits);
                c.declare_param("me");
                let mut np = 1;
                if let Some(f) = f {
                    for p in &f.params {
                        c.declare_param(&p.name);
                    }
                    np += f.params.len();
                }
                c.flush_param_boxes();
                let body: &[Stmt] = f.map_or(&[][..], |f| &f.body[..]);
                let explicit = matches!(body.first().map(|s| &s.kind), Some(StmtKind::Expr(Expr { kind: ExprKind::FuncCall(q, a), .. }))
                    if q.ends_with("::new") && matches!(a.first().map(|x| &x.kind), Some(ExprKind::Ident(n)) if n.eq_ignore_ascii_case("me")));
                if explicit {
                    c.stmt(&body[0]);
                } else if let Some(b) = base_of(&class_map, class) {
                    let bi = c.func_index[&format!("{}::new", b.name.to_lowercase())];
                    c.load_var("me");
                    c.emit(Op::Call(bi, 1));
                    c.emit(Op::Pop);
                }
                for m in &class.members {
                    if let MemberKind::Field(fd) | MemberKind::Property(fd) = &m.kind {
                        if let (false, false, Some(init)) = (m.shared, fd.is_const, &fd.init) {
                            c.f.line = init.span.line;
                            c.load_var("me");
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
    c.f.boxed = boxed_of(&prog.body, &[]);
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
                StmtKind::Class(cd) if cd.type_params.is_empty() => {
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
                StmtKind::Func(_) | StmtKind::Module(_) | StmtKind::Class(_) | StmtKind::Enum(_) | StmtKind::Delegate(_) => {}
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
    let extras = std::mem::take(&mut c.extras);
    compiled.extend(extras);
    compiled.push(main);
    c.bc.main = compiled.len() - 1;
    c.bc.functions = compiled;
    c.bc
}
