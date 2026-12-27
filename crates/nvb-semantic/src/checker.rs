use crate::builtins::*;
use nvb_syntax::*;
use std::collections::{HashMap, HashSet};

mod classes;
mod generics;
mod natives;
use classes::*;
use natives::*;

#[derive(Clone)]
struct VarInfo {
    ty: Ty,
    is_const: bool,
    narrowed: bool,
}

#[derive(Clone)]
struct ParamSig {
    name: String,
    ty: Ty,
    optional: bool,
    param_array: bool,
    default: Option<Expr>,
}

#[derive(Clone)]
struct FuncSig {
    qname: String,
    display: String,
    params: Vec<ParamSig>,
    ret: Ty,
    private: bool,
    #[allow(dead_code)]
    module: Option<String>,
}

#[derive(Clone)]
struct GlobalInfo {
    ty: Ty,
    is_const: bool,
}

#[derive(Clone)]
struct EnumInfo {
    name: String,
    #[allow(dead_code)]
    flags: bool,
    /// (lowercase name, declared name, value)
    members: Vec<(String, String, i64)>,
}

enum PathKind {
    Enum(String),
    Namespace,
    Module(String),
    Class(&'static str),
    UserClass(String),
}

struct FuncCtx {
    /// declared `Async`, so `Await` is allowed
    is_async: bool,
    ret: Ty,
    is_sub: bool,
    /// lambda whose return type is inferred from its Return statements
    infer: bool,
    rets: Vec<Ty>,
}

struct Checker {
    diags: Vec<Diagnostic>,
    funcs: HashMap<String, FuncSig>,
    modules: HashMap<String, String>,
    namespaces: HashSet<String>,
    globals: HashMap<String, GlobalInfo>,
    scopes: Vec<HashMap<String, VarInfo>>,
    cur_module: Option<String>,
    func: Option<FuncCtx>,
    loops: Vec<LoopKind>,
    imports: HashSet<String>,
    narrowed_globals: HashSet<String>,
    enums: HashMap<String, EnumInfo>,
    generic_classes: HashMap<String, ClassDecl>,
    generic_funcs: HashMap<String, (FuncDecl, Option<String>)>,
    pending: Vec<(Stmt, Option<String>)>,
    delegates: HashMap<String, Ty>,
    tparams: HashSet<String>,
    classes: HashMap<String, ClassInfo>,
    cur_class: Option<String>,
    in_shared: bool,
}

fn lower(s: &str) -> String {
    s.to_lowercase()
}

fn take(e: &mut Expr) -> Expr {
    let span = e.span;
    std::mem::replace(e, Expr::new(ExprKind::Nothing, span))
}

fn widening(from: &Ty, to: &Ty) -> bool {
    use Ty::*;
    matches!(
        (from, to),
        (Byte, Short) | (Byte, Integer) | (Byte, Long) | (Byte, Single) | (Byte, Double)
            | (Short, Integer) | (Short, Long) | (Short, Single) | (Short, Double)
            | (Integer, Long) | (Integer, Single) | (Integer, Double)
            | (Long, Double)
            | (Single, Double)
    )
}

fn assignable(from: &Ty, to: &Ty) -> bool {
    if matches!(from, Ty::Unknown) || matches!(to, Ty::Unknown) {
        return true;
    }
    if from == to {
        return true;
    }
    match (from, to) {
        (Ty::Func(pa, ra), Ty::Func(pb, rb)) => pa == pb && (ra == rb || matches!(**ra, Ty::Unknown) || matches!(**rb, Ty::Unknown)),
        (Ty::Unit, _) => false,
        (_, Ty::Object) | (_, Ty::Variant) => true,
        (Ty::Null, Ty::Nullable(_)) => true,
        (Ty::Nullable(a), Ty::Nullable(b)) => assignable(a, b),
        (_, Ty::Nullable(b)) => assignable(from, b),
        (Ty::Nullable(_), _) => false,
        _ => widening(from, to),
    }
}

fn promote(a: &Ty, b: &Ty) -> Ty {
    let r = a.rank().unwrap_or(0).max(b.rank().unwrap_or(0));
    match r {
        6 => Ty::Double,
        5 => Ty::Single,
        4 => Ty::Long,
        _ => Ty::Integer,
    }
}


/// Variables known to be non-Nothing (when the condition is true, when it is false).
fn null_facts(e: &Expr) -> (Vec<String>, Vec<String>) {
    match &e.kind {
        ExprKind::Binary(op @ (BinOp::Ne | BinOp::Eq), a, b) => {
            let name = match (&a.kind, &b.kind) {
                (ExprKind::Ident(x), ExprKind::Nothing) => Some(x.clone()),
                (ExprKind::Nothing, ExprKind::Ident(x)) => Some(x.clone()),
                (ExprKind::Global(k), ExprKind::Nothing) => Some(format!("@{}", k)),
                (ExprKind::Nothing, ExprKind::Global(k)) => Some(format!("@{}", k)),
                _ => None,
            };
            match name {
                Some(n) if *op == BinOp::Ne => (vec![n], vec![]),
                Some(n) => (vec![], vec![n]),
                None => (vec![], vec![]),
            }
        }
        ExprKind::Binary(BinOp::AndAlso, a, b) => {
            let (mut ta, _) = null_facts(a);
            let (tb, _) = null_facts(b);
            ta.extend(tb);
            (ta, vec![])
        }
        ExprKind::Binary(BinOp::OrElse, a, b) => {
            let (_, mut fa) = null_facts(a);
            let (_, fb) = null_facts(b);
            fa.extend(fb);
            (vec![], fa)
        }
        ExprKind::Unary(UnOp::Not, a) => {
            let (t, f) = null_facts(a);
            (f, t)
        }
        _ => (vec![], vec![]),
    }
}

fn always_exits(stmts: &[Stmt]) -> bool {
    match stmts.last().map(|s| &s.kind) {
        Some(StmtKind::Return(_)) | Some(StmtKind::Throw(_)) | Some(StmtKind::Exit(_)) | Some(StmtKind::Continue(_)) => {
            true
        }
        Some(StmtKind::If { branches, else_body: Some(eb) }) => {
            branches.iter().all(|(_, b)| always_exits(b)) && always_exits(eb)
        }
        _ => false,
    }
}

fn always_returns(stmts: &[Stmt]) -> bool {
    match stmts.last().map(|s| &s.kind) {
        Some(StmtKind::Return(_)) | Some(StmtKind::Throw(_)) => true,
        Some(StmtKind::If { branches, else_body: Some(eb) }) => {
            branches.iter().all(|(_, b)| always_returns(b)) && always_returns(eb)
        }
        Some(StmtKind::Select(s)) => {
            s.else_body.as_ref().map_or(false, |b| always_returns(b)) && s.cases.iter().all(|c| always_returns(&c.body))
        }
        Some(StmtKind::Using(u)) => always_returns(&u.body),
        Some(StmtKind::Try(t)) => {
            (always_returns(&t.body) && t.catches.iter().all(|c| always_returns(&c.body)))
                || t.finally.as_ref().map_or(false, |f| always_returns(f))
        }
        Some(StmtKind::While { cond, .. }) => matches!(cond.kind, ExprKind::Bool(true)),
        _ => false,
    }
}

fn is_const_expr(e: &Expr, ck: &Checker) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Char(_) | ExprKind::Bool(_) | ExprKind::Nothing => true,
        ExprKind::Unary(_, a) => is_const_expr(a, ck),
        ExprKind::Binary(_, a, b) => is_const_expr(a, ck) && is_const_expr(b, ck),
        ExprKind::Convert(a, _) => is_const_expr(a, ck),
        ExprKind::Static(_) => true,
        ExprKind::Ident(n) => ck.scopes.iter().rev().find_map(|s| s.get(&lower(n))).map_or(false, |v| v.is_const),
        ExprKind::Global(q) => ck.globals.get(q).map_or(false, |g| g.is_const),
        _ => false,
    }
}

impl Checker {
    fn err(&mut self, code: &'static str, span: Span, msg: impl Into<String>) {
        self.diags.push(Diagnostic::error(code, span, msg));
    }
    fn err_hint(&mut self, code: &'static str, span: Span, msg: impl Into<String>, hint: impl Into<String>) {
        self.diags.push(Diagnostic::error(code, span, msg).with_hint(hint));
    }

    // ---------------------------------------------------------------- types
    fn resolve_type(&mut self, t: &TypeRef) -> Ty {
        let name = lower(&t.name);
        let base = match name.as_str() {
            "integer" => Ty::Integer,
            "long" => Ty::Long,
            "short" => Ty::Short,
            "byte" => Ty::Byte,
            "single" => Ty::Single,
            "double" => Ty::Double,
            "boolean" => Ty::Boolean,
            "char" => Ty::Char,
            "string" => Ty::String,
            "object" => Ty::Object,
            "variant" => Ty::Variant,
            "array" | "list" => {
                if t.args.len() != 1 {
                    self.err("NVB2002", t.span, format!("'{}' needs exactly one type argument, e.g. {}<Integer>", t.name, t.name));
                    return Ty::Unknown;
                }
                let inner = self.resolve_type(&t.args[0]);
                if name == "array" { Ty::Array(Box::new(inner)) } else { Ty::List(Box::new(inner)) }
            }
            "datetime" => Ty::DateTime,
            "timespan" => Ty::TimeSpan,
            "task" => match t.args.len() {
                0 => Ty::Task(Box::new(Ty::Unit)),
                1 => {
                    let inner = self.resolve_type(&t.args[0]);
                    Ty::Task(Box::new(inner))
                }
                _ => {
                    self.err("NVB2002", t.span, "'Task' takes at most one type argument");
                    return Ty::Unknown;
                }
            },
            n if canonical_native(n).is_some() && !self.classes.contains_key(n) && !self.generic_classes.contains_key(n) => {
                let c = canonical_native(n).unwrap();
                let ok = native_type_imports(c).iter().any(|i| self.imports.contains(*i)) || self.imports.contains("nvb");
                if !ok {
                    let need = ns_display(native_type_imports(c)[0]);
                    self.err_hint("NVB2004", t.span, format!("type '{}' requires 'Imports {}'", c, need), format!("add 'Imports {}' at the top of the file", need));
                }
                Ty::Native(c.to_string())
            }
            "func" | "action" => {
                let mut tys = Vec::new();
                for a in &t.args {
                    tys.push(self.resolve_type(a));
                }
                if name == "func" {
                    if tys.is_empty() {
                        self.err("NVB2002", t.span, "'Func' needs at least one type argument: the last one is the return type");
                        return Ty::Unknown;
                    }
                    let ret = tys.pop().unwrap();
                    Ty::Func(tys, Box::new(ret))
                } else {
                    Ty::Func(tys, Box::new(Ty::Unit))
                }
            }
            "set" | "queue" | "stack" => {
                if t.args.len() != 1 {
                    self.err("NVB2002", t.span, format!("'{}' needs exactly one type argument, e.g. {}<Integer>", t.name, t.name));
                    return Ty::Unknown;
                }
                let inner = Box::new(self.resolve_type(&t.args[0]));
                if name == "set" && !matches!(*inner, Ty::String | Ty::Integer | Ty::Long | Ty::Char | Ty::Boolean | Ty::Short | Ty::Byte | Ty::Unknown | Ty::Enum(_)) {
                    self.err("NVB2062", t.span, format!("'{}' cannot be used as a Set element", inner));
                }
                match name.as_str() {
                    "set" => Ty::Set(inner),
                    "queue" => Ty::Queue(inner),
                    _ => Ty::Stack(inner),
                }
            }
            "dictionary" => {
                if t.args.len() != 2 {
                    self.err("NVB2002", t.span, "'Dictionary' needs two type arguments, e.g. Dictionary<String, Integer>");
                    return Ty::Unknown;
                }
                let k = self.resolve_type(&t.args[0]);
                let v = self.resolve_type(&t.args[1]);
                if !matches!(k, Ty::String | Ty::Integer | Ty::Long | Ty::Char | Ty::Boolean | Ty::Short | Ty::Byte | Ty::Unknown) {
                    self.err("NVB2062", t.span, format!("'{}' cannot be used as a Dictionary key", k));
                }
                Ty::Dict(Box::new(k), Box::new(v))
            }
            "decimal" => {
                self.err_hint(
                    "NVB2091",
                    t.span,
                    format!("type '{}' is not implemented yet in this NVB build", t.name),
                    "see docs/STATUS.md for the implementation status",
                );
                return Ty::Unknown;
            }
            _ => {
                if self.tparams.contains(&lower(&t.name)) {
                    Ty::Param(t.name.clone())
                } else if self.generic_classes.contains_key(&lower(&t.name)) {
                    if t.args.is_empty() {
                        self.err_hint("NVB2002", t.span, format!("generic type '{}' needs type arguments", t.name), format!("write {}(Of <Type>)", t.name));
                        return Ty::Unknown;
                    }
                    let mut targs = Vec::new();
                    for a in &t.args {
                        targs.push(self.resolve_type(a));
                    }
                    let l = lower(&t.name);
                    let inst = self.instantiate_class(&l, targs, t.span);
                    return if t.nullable && !matches!(inst, Ty::Unknown) { Ty::Nullable(Box::new(inst)) } else { inst };
                } else if let Some(d) = self.delegates.get(&lower(&t.name)) {
                    d.clone()
                } else if let Some(ei) = self.enums.get(&lower(&t.name)) {
                    Ty::Enum(ei.name.clone())
                } else if let Some(ci) = self.classes.get(&lower(&t.name)) {
                    Ty::Class(ci.name.clone())
                } else if KNOWN_EXCEPTIONS.iter().any(|e| e.eq_ignore_ascii_case(&t.name)) {
                    Ty::Exception
                } else {
                    self.err("NVB2001", t.span, format!("unknown type '{}'", t.name));
                    return Ty::Unknown;
                }
            }
        };
        if t.nullable { Ty::Nullable(Box::new(base)) } else { base }
    }

    fn convert_to(&mut self, e: &mut Expr, target: &Ty) {
        if e.ty == *target || matches!(e.ty, Ty::Unknown) {
            return;
        }
        let span = e.span;
        let inner = take(e);
        *e = Expr { kind: ExprKind::Convert(Box::new(inner), target.clone()), span, ty: target.clone() };
    }

    fn coerce(&mut self, e: &mut Expr, to: &Ty) -> bool {
        let from = e.ty.clone();
        if matches!(from, Ty::Unit) {
            self.err("NVB2032", e.span, "this expression does not return a value");
            return false;
        }
        // integer literal narrowing: Dim b As Byte = 5
        if let (ExprKind::Int(v), Ty::Byte | Ty::Short) = (&e.kind, to.strip_nullable()) {
            let ok = match to.strip_nullable() {
                Ty::Byte => (0..=255).contains(v),
                _ => (-32768..=32767).contains(v),
            };
            if ok {
                let t = to.strip_nullable().clone();
                self.convert_to(e, &t);
                return true;
            }
        }
        if let (ExprKind::Float(_), Ty::Single) = (&e.kind, to.strip_nullable()) {
            self.convert_to(e, &Ty::Single);
            return true;
        }
        if self.is_assignable(&from, to) {
            let target = to.strip_nullable().clone();
            if from.is_numeric() && target.is_numeric() && from != target {
                self.convert_to(e, &target);
            }
            return true;
        }
        if let (Ty::Nullable(inner), false) = (&from, to.is_nullable()) {
            if self.is_assignable(inner, to) {
                self.err_hint(
                    "NVB2031",
                    e.span,
                    format!("'{}' may be Nothing but '{}' is required", from, to),
                    "check it first with 'If x <> Nothing Then', or provide a default with '??'",
                );
                return false;
            }
        }
        if from.is_numeric() && to.is_numeric() {
            self.err_hint(
                "NVB2020",
                e.span,
                format!("cannot implicitly convert '{}' to '{}' (information could be lost)", from, to),
                format!("use an explicit conversion such as {}(...)", match to {
                    Ty::Integer => "CInt",
                    Ty::Long => "CLng",
                    Ty::Single => "CSng",
                    Ty::Byte => "CByte",
                    Ty::Short => "CShort",
                    _ => "CDbl",
                }),
            );
        } else {
            self.err("NVB2020", e.span, format!("cannot convert '{}' to '{}'", from, to));
        }
        false
    }

    fn require_bool(&mut self, e: &mut Expr) {
        match e.ty {
            Ty::Boolean | Ty::Unknown => {}
            _ => {
                let t = e.ty.clone();
                self.err_hint("NVB2021", e.span, format!("condition must be Boolean, found '{}'", t), "use a comparison such as 'x <> 0'");
            }
        }
    }

    // ---------------------------------------------------------------- scopes
    fn push(&mut self) {
        self.scopes.push(HashMap::new());
    }
    fn pop(&mut self) {
        self.scopes.pop();
    }
    fn lookup_var(&self, name: &str) -> Option<&VarInfo> {
        let l = lower(name);
        self.scopes.iter().rev().find_map(|s| s.get(&l))
    }
    fn find_var_mut(&mut self, name: &str) -> Option<&mut VarInfo> {
        let l = lower(name);
        self.scopes.iter_mut().rev().find_map(|s| s.get_mut(&l))
    }
    fn declare_local(&mut self, name: &str, span: Span, ty: Ty, is_const: bool) {
        let l = lower(name);
        if self.scopes.last().map_or(false, |s| s.contains_key(&l)) {
            self.err_hint(
                "NVB2003",
                span,
                format!("'{}' is already declared in this scope", name),
                "identifiers are case-insensitive: names that differ only by case are the same",
            );
            return;
        }
        if let Some(s) = self.scopes.last_mut() {
            s.insert(l, VarInfo { ty, is_const, narrowed: false });
        }
    }
    fn narrow(&mut self, names: &[String]) -> Vec<(String, bool)> {
        let mut saved = Vec::new();
        for n in names {
            if let Some(k) = n.strip_prefix('@') {
                let was = self.narrowed_globals.contains(k);
                if self.globals.get(k).map_or(false, |g| matches!(g.ty, Ty::Nullable(_))) {
                    saved.push((n.clone(), was));
                    self.narrowed_globals.insert(k.to_string());
                }
            } else if let Some(v) = self.find_var_mut(n) {
                if matches!(v.ty, Ty::Nullable(_)) {
                    saved.push((n.clone(), v.narrowed));
                    v.narrowed = true;
                }
            }
        }
        saved
    }
    fn restore(&mut self, saved: Vec<(String, bool)>) {
        for (n, old) in saved {
            if let Some(k) = n.strip_prefix('@') {
                if old {
                    self.narrowed_globals.insert(k.to_string());
                } else {
                    self.narrowed_globals.remove(k);
                }
            } else if let Some(v) = self.find_var_mut(&n) {
                v.narrowed = old;
            }
        }
    }

    fn global_key(&self, name: &str) -> Option<String> {
        let l = lower(name);
        if let Some(m) = &self.cur_module {
            let k = format!("{}.{}", m, l);
            if self.globals.contains_key(&k) {
                return Some(k);
            }
        }
        if self.globals.contains_key(&l) { Some(l) } else { None }
    }

    fn func_key(&self, name: &str) -> Option<String> {
        let l = lower(name);
        if let Some(m) = &self.cur_module {
            let k = format!("{}.{}", m, l);
            if self.funcs.contains_key(&k) {
                return Some(k);
            }
        }
        if self.funcs.contains_key(&l) { Some(l) } else { None }
    }

    // ---------------------------------------------------------------- collection passes
    fn collect(&mut self, stmts: &mut [Stmt], module: Option<&str>) {
        for s in stmts.iter_mut() {
            let span = s.span;
            match &mut s.kind {
                StmtKind::Func(f) => self.collect_func(f, module),
                StmtKind::Module(m) => {
                    if module.is_some() {
                        self.err("NVB2013", span, "a Module cannot be declared inside another Module");
                        continue;
                    }
                    let l = lower(&m.name);
                    if self.modules.contains_key(&l) {
                        self.err("NVB2003", span, format!("module '{}' is already declared", m.name));
                    }
                    self.modules.insert(l.clone(), m.name.clone());
                    self.collect(&mut m.members, Some(&l));
                }
                StmtKind::Namespace(n) => {
                    if module.is_some() {
                        self.err("NVB2013", span, "a Namespace cannot be declared inside a Module");
                        continue;
                    }
                    for part in n.name.split('.') {
                        self.namespaces.insert(lower(part));
                    }
                    self.collect(&mut n.members, None);
                }
                _ => {}
            }
        }
    }

    fn collect_func(&mut self, f: &mut FuncDecl, module: Option<&str>) {
        if !f.type_params.is_empty() {
            return;
        }
        let lname = lower(&f.name);
        let qname = match module {
            Some(m) => format!("{}.{}", m, lname),
            None => lname.clone(),
        };
        if self.funcs.contains_key(&qname) {
            self.err("NVB2003", f.span, format!("'{}' is already declared", f.name));
        }
        let display = match module {
            Some(_) => format!("{}.{}", self.modules.get(module.unwrap()).cloned().unwrap_or_default(), f.name),
            None => f.name.clone(),
        };
        let sig = self.make_sig(f, qname.clone(), display, module);
        self.funcs.insert(qname, sig);
    }

    fn make_sig(&mut self, f: &mut FuncDecl, qname: String, display: String, module: Option<&str>) -> FuncSig {
        let mut params = Vec::new();
        let mut seen = HashSet::new();
        for p in f.params.iter_mut() {
            if p.byref {
                self.err_hint("NVB2090", p.span, "ByRef parameters are not implemented yet in this NVB build", "pass the value and return the result instead");
            }
            if p.param_array && (p.optional || p.byref) {
                self.err("NVB2010", p.span, "a ParamArray parameter cannot be Optional or ByRef");
            }
            if !seen.insert(lower(&p.name)) {
                self.err("NVB2003", p.span, format!("parameter '{}' is declared twice", p.name));
            }
            let ty = match &p.ty {
                Some(t) => {
                    let t = t.clone();
                    self.resolve_type(&t)
                }
                None => {
                    self.err_hint("NVB2010", p.span, format!("parameter '{}' needs a type", p.name), format!("write '{} As <Type>'", p.name));
                    Ty::Unknown
                }
            };
            let ty = if p.param_array || p.array_suffix { Ty::Array(Box::new(ty)) } else { ty };
            let mut default = None;
            if let Some(d) = &mut p.default {
                let mut d2 = d.clone();
                self.check_expr(&mut d2, Some(&ty));
                self.coerce(&mut d2, &ty);
                if !is_const_expr(&d2, self) {
                    self.err("NVB2023", d2.span, "a default value must be a constant expression");
                }
                default = Some(d2);
            } else if p.optional {
                self.err("NVB2010", p.span, format!("optional parameter '{}' needs a default value", p.name));
            }
            params.push(ParamSig { name: p.name.clone(), ty, optional: p.optional || p.default.is_some(), param_array: p.param_array, default });
        }
        if let Some(i) = params.iter().position(|p| p.param_array) {
            if i + 1 != params.len() {
                self.err("NVB2010", f.span, "a ParamArray parameter must be the last parameter");
            }
        }
        let ret = if f.is_sub {
            Ty::Unit
        } else {
            match &f.ret {
                Some(t) => {
                    let t = t.clone();
                    self.resolve_type(&t)
                }
                None => {
                    self.err_hint("NVB2011", f.span, format!("function '{}' needs a return type", f.name), "write 'Function Name(...) As <Type>' (return type inference is not implemented yet)");
                    Ty::Unknown
                }
            }
        };
        if f.is_async && !f.is_sub && !matches!(ret, Ty::Task(_) | Ty::Unknown) {
            self.err_hint("NVB2086", f.span, format!("an Async Function must return Task or Task(Of T), not '{}'", ret), "write 'Async Function F() As Task(Of Integer)'");
        }
        f.qname = qname.clone();
        f.param_tys = params.iter().map(|p| p.ty.clone()).collect();
        f.ret_ty = ret.clone();
        FuncSig { qname, display, params, ret, private: f.private, module: module.map(|s| s.to_string()) }
    }

    fn declare_globals(&mut self, stmts: &mut [Stmt], module: Option<&str>) {
        for s in stmts.iter_mut() {
            let span = s.span;
            match &mut s.kind {
                StmtKind::Dim(d) => {
                    let saved = self.cur_module.clone();
                    self.cur_module = module.map(|m| m.to_string());
                    self.check_dim(d, span, true);
                    self.cur_module = saved;
                }
                StmtKind::Module(m) => {
                    let l = lower(&m.name);
                    self.declare_globals(&mut m.members, Some(&l));
                }
                StmtKind::Namespace(n) => self.declare_globals(&mut n.members, None),
                _ => {}
            }
        }
    }

    fn check_dim(&mut self, d: &mut DimDecl, span: Span, global: bool) {
        let declared = d.ty.clone().map(|t| self.resolve_type(&t));
        let mut ty = declared.clone().unwrap_or(Ty::Unknown);
        if let Some(init) = &mut d.init {
            self.check_expr(init, declared.as_ref());
            match &declared {
                Some(t) => {
                    self.coerce(init, t);
                }
                None => {
                    ty = init.ty.clone();
                    if matches!(ty, Ty::Null) {
                        self.err_hint("NVB2012", d.name_span, format!("cannot infer the type of '{}' from 'Nothing'", d.name), "declare it with a nullable type, e.g. 'As String?'");
                        ty = Ty::Unknown;
                    } else if matches!(ty, Ty::Unit) {
                        self.err("NVB2032", init.span, "this expression does not return a value");
                        ty = Ty::Unknown;
                    }
                }
            }
            if d.is_const && !is_const_expr(init, self) {
                self.err("NVB2023", init.span, "a Const must be initialized with a constant expression");
            }
        } else if declared.is_none() {
            self.err_hint("NVB2012", d.name_span, format!("cannot infer the type of '{}'", d.name), "add a type ('Dim x As Integer') or an initial value ('Dim x = 0')");
        } else if d.is_const {
            self.err("NVB2023", d.name_span, "a Const needs an initial value");
        }
        d.resolved = ty.clone();
        d.is_global = global;
        if global {
            let l = lower(&d.name);
            let q = match &self.cur_module {
                Some(m) => format!("{}.{}", m, l),
                None => l,
            };
            if self.globals.contains_key(&q) {
                self.err_hint("NVB2003", span, format!("'{}' is already declared in this scope", d.name), "identifiers are case-insensitive");
            }
            d.qname = q.clone();
            self.globals.insert(q, GlobalInfo { ty, is_const: d.is_const });
        } else {
            self.declare_local(&d.name.clone(), d.name_span, ty, d.is_const);
        }
    }

    // ---------------------------------------------------------------- items
    fn check_items(&mut self, stmts: &mut [Stmt], module: Option<&str>) {
        for s in stmts.iter_mut() {
            let span = s.span;
            match &mut s.kind {
                StmtKind::Func(f) => {
                    if f.type_params.is_empty() {
                        self.check_func(f, module)
                    }
                }
                StmtKind::Module(m) => {
                    let l = lower(&m.name);
                    self.check_items(&mut m.members, Some(&l));
                }
                StmtKind::Namespace(n) => self.check_items(&mut n.members, None),
                StmtKind::Class(c) => {
                    if module.is_some() {
                        self.err("NVB2013", span, "a Class cannot be declared inside a Module");
                    } else {
                        self.check_class_bodies(c);
                    }
                }
                StmtKind::Enum(_) | StmtKind::Delegate(_) => {}
                StmtKind::Dim(_) => {}
                _ => {
                    if module.is_some() {
                        self.err("NVB2014", span, "only declarations (Sub, Function, Dim, Const) are allowed inside a Module");
                    } else {
                        self.check_stmt(s);
                    }
                }
            }
        }
    }

    fn check_func(&mut self, f: &mut FuncDecl, module: Option<&str>) {
        self.cur_module = module.map(|m| m.to_string());
        let ret_ctx = match (&f.ret_ty, f.is_async && !f.is_sub) {
            (Ty::Task(t), true) => (**t).clone(),
            (r, _) => r.clone(),
        };
        let ctx_is_sub = f.is_sub || (f.is_async && matches!(&f.ret_ty, Ty::Task(t) if matches!(**t, Ty::Unit)));
        self.func = Some(FuncCtx { ret: ret_ctx, is_async: f.is_async, is_sub: ctx_is_sub, infer: false, rets: Vec::new() });
        self.loops.clear();
        self.push();
        for (p, ty) in f.params.iter().zip(f.param_tys.clone()) {
            self.declare_local(&p.name, p.span, ty, false);
        }
        self.check_block_noscope(&mut f.body);
        self.pop();
        if !f.is_sub && !matches!(f.ret_ty, Ty::Unknown) && !always_returns(&f.body) {
            self.diags.push(
                Diagnostic::warning("NVB2045", f.span, format!("not all code paths of '{}' return a value", f.name))
                    .with_hint("a default value is returned when the end of the function is reached"),
            );
        }
        self.func = None;
        self.cur_module = None;
    }

    // ---------------------------------------------------------------- statements
    fn check_block(&mut self, stmts: &mut [Stmt]) {
        self.push();
        self.check_block_noscope(stmts);
        self.pop();
    }

    fn check_block_noscope(&mut self, stmts: &mut [Stmt]) {
        for s in stmts.iter_mut() {
            self.check_stmt(s);
        }
    }

    fn check_stmt(&mut self, s: &mut Stmt) {
        let span = s.span;
        match &mut s.kind {
            StmtKind::Dim(d) => {
                if !self.scopes.is_empty() {
                    self.check_dim(d, span, false);
                }
            }
            StmtKind::Assign { target, op, value } => self.check_assign(target, op, value, span),
            StmtKind::Expr(e) => {
                self.check_expr(e, None);
                if !matches!(e.kind, ExprKind::FuncCall(..) | ExprKind::BuiltinCall(..) | ExprKind::MethodCall(..) | ExprKind::Convert(..) | ExprKind::CallValue(..)) && !matches!(e.ty, Ty::Unknown) {
                    self.err("NVB2034", e.span, "this expression cannot be used as a statement");
                }
            }
            StmtKind::Print(args) => {
                for a in args.iter_mut() {
                    self.check_expr(a, None);
                    self.enum_text(a);
                    if matches!(a.ty, Ty::Unit) {
                        self.err("NVB2032", a.span, "this expression does not return a value");
                    }
                }
            }
            StmtKind::If { branches, else_body } => {
                let mut pending_false: Vec<String> = Vec::new();
                let mut after_true: Vec<String> = Vec::new();
                let single = branches.len() == 1 && else_body.is_none();
                for (cond, body) in branches.iter_mut() {
                    let saved_f = self.narrow(&pending_false);
                    self.check_expr(cond, None);
                    self.require_bool(cond);
                    let (t, f) = null_facts(cond);
                    let saved_t = self.narrow(&t);
                    self.check_block(body);
                    self.restore(saved_t);
                    self.restore(saved_f);
                    if single && always_exits(body) {
                        after_true = f.clone();
                    }
                    pending_false.extend(f);
                }
                if let Some(eb) = else_body {
                    let saved = self.narrow(&pending_false);
                    self.check_block(eb);
                    self.restore(saved);
                }
                // `If x = Nothing Then Return` => x is non-null afterwards
                self.narrow(&after_true);
            }
            StmtKind::Select(sel) => {
                self.check_expr(&mut sel.subject, None);
                let st = sel.subject.ty.clone();
                for c in sel.cases.iter_mut() {
                    for it in c.items.iter_mut() {
                        match it {
                            CaseItem::Value(e) => {
                                self.check_expr(e, None);
                                self.check_comparable(&st, &e.ty.clone(), e.span, false);
                            }
                            CaseItem::Range(a, b) => {
                                self.check_expr(a, None);
                                self.check_expr(b, None);
                                self.check_comparable(&st, &a.ty.clone(), a.span, true);
                                self.check_comparable(&st, &b.ty.clone(), b.span, true);
                            }
                            CaseItem::Is(op, e) => {
                                self.check_expr(e, None);
                                let ord = !matches!(op, BinOp::Eq | BinOp::Ne);
                                self.check_comparable(&st, &e.ty.clone(), e.span, ord);
                            }
                        }
                    }
                    self.check_block(&mut c.body);
                }
                if let Some(eb) = &mut sel.else_body {
                    self.check_block(eb);
                }
            }
            StmtKind::For(f) => {
                self.check_expr(&mut f.start, None);
                self.check_expr(&mut f.end, None);
                if let Some(st) = &mut f.step {
                    self.check_expr(st, None);
                }
                let ty = match &f.var_ty {
                    Some(t) => {
                        let t = t.clone();
                        self.resolve_type(&t)
                    }
                    None => f.start.ty.clone(),
                };
                if !ty.is_numeric() && !matches!(ty, Ty::Unknown) {
                    self.err("NVB2025", f.var_span, format!("a For loop variable must be numeric, found '{}'", ty));
                }
                self.coerce(&mut f.start, &ty);
                self.coerce(&mut f.end, &ty);
                if let Some(st) = &mut f.step {
                    self.coerce(st, &ty);
                }
                f.resolved = ty.clone();
                self.push();
                self.declare_local(&f.var.clone(), f.var_span, ty, false);
                self.loops.push(LoopKind::For);
                self.check_block_noscope(&mut f.body);
                self.loops.pop();
                self.pop();
            }
            StmtKind::ForEach(f) => {
                self.check_expr(&mut f.iter, None);
                let elem = match &f.iter.ty {
                    Ty::Array(t) | Ty::List(t) | Ty::Set(t) | Ty::Queue(t) | Ty::Stack(t) => (**t).clone(),
                    Ty::String => Ty::Char,
                    Ty::Dict(k, v) => Ty::Pair(k.clone(), v.clone()),
                    Ty::Unknown => Ty::Unknown,
                    other => {
                        let o = other.clone();
                        self.err_hint("NVB2026", f.iter.span, format!("cannot iterate over '{}'", o), "For Each works on arrays, lists, dictionaries and strings");
                        Ty::Unknown
                    }
                };
                let ty = match &f.var_ty {
                    Some(t) => {
                        let t = t.clone();
                        let declared = self.resolve_type(&t);
                        if !self.is_assignable(&elem, &declared) {
                            self.err("NVB2020", f.var_span, format!("cannot convert element type '{}' to '{}'", elem, declared));
                        }
                        declared
                    }
                    None => elem,
                };
                f.resolved = ty.clone();
                self.push();
                self.declare_local(&f.var.clone(), f.var_span, ty, false);
                self.loops.push(LoopKind::For);
                self.check_block_noscope(&mut f.body);
                self.loops.pop();
                self.pop();
            }
            StmtKind::While { cond, body } => {
                self.check_expr(cond, None);
                self.require_bool(cond);
                let (t, _) = null_facts(cond);
                let saved = self.narrow(&t);
                self.loops.push(LoopKind::While);
                self.check_block(body);
                self.loops.pop();
                self.restore(saved);
            }
            StmtKind::Do(d) => {
                if let Some(c) = &mut d.cond {
                    self.check_expr(c, None);
                    self.require_bool(c);
                }
                self.loops.push(LoopKind::Do);
                self.check_block(&mut d.body);
                self.loops.pop();
            }
            StmtKind::Exit(k) => {
                let ok = match k {
                    ExitKind::For => self.loops.contains(&LoopKind::For),
                    ExitKind::While => self.loops.contains(&LoopKind::While),
                    ExitKind::Do => self.loops.contains(&LoopKind::Do),
                    ExitKind::Function => self.func.as_ref().map_or(false, |f| !f.is_sub),
                    ExitKind::Sub => self.func.as_ref().map_or(false, |f| f.is_sub),
                };
                if !ok {
                    self.err("NVB2041", span, format!("'Exit {:?}' is not inside a matching block", k));
                }
            }
            StmtKind::Continue(k) => {
                if !self.loops.contains(k) {
                    self.err("NVB2041", span, format!("'Continue {:?}' is not inside a matching loop", k));
                }
            }
            StmtKind::Return(v) => match &self.func {
                None => self.err("NVB2042", span, "'Return' is only allowed inside a Function or Sub"),
                Some(ctx) => {
                    let (ret, is_sub, infer) = (ctx.ret.clone(), ctx.is_sub, ctx.infer);
                    match v {
                        Some(e) if infer => {
                            self.check_expr(e, None);
                            if matches!(e.ty, Ty::Unit | Ty::Null) {
                                self.err_hint("NVB2012", e.span, "cannot infer the return type of this lambda", "declare it: Function(x As Integer) As Integer");
                            }
                            let t = e.ty.clone();
                            if let Some(c) = self.func.as_mut() {
                                c.rets.push(t);
                            }
                        }
                        Some(e) => {
                            self.check_expr(e, Some(&ret));
                            if is_sub {
                                self.err("NVB2043", span, "a Sub cannot return a value");
                            } else {
                                self.coerce(e, &ret);
                            }
                        }
                        None => {
                            if !is_sub {
                                self.err("NVB2044", span, format!("this Function must return a value of type '{}'", ret));
                            }
                        }
                    }
                }
            },
            StmtKind::Try(t) => {
                self.check_block(&mut t.body);
                for c in t.catches.iter_mut() {
                    self.push();
                    if let Some(tr) = &c.ty {
                        let tr = tr.clone();
                        let rt = self.resolve_type(&tr);
                        if !matches!(rt, Ty::Exception | Ty::Unknown) {
                            self.err("NVB2060", tr.span, "a Catch clause needs an exception type");
                        }
                    }
                    if let Some(v) = &c.var {
                        self.declare_local(&v.clone(), c.var_span, Ty::Exception, false);
                    }
                    self.check_block_noscope(&mut c.body);
                    self.pop();
                }
                if let Some(f) = &mut t.finally {
                    self.check_block(f);
                }
            }
            StmtKind::Using(u) => {
                self.push();
                self.check_dim(&mut u.decl, span, false);
                let ty = u.decl.resolved.clone();
                let ok = match &ty {
                    Ty::Class(n) => self.class_conforms(n, "IDisposable"),
                    Ty::Unknown => true,
                    _ => false,
                };
                if !ok {
                    self.err_hint("NVB2085", u.decl.name_span, format!("'Using' needs a value whose type implements IDisposable, found '{}'", ty), "declare 'Implements IDisposable' and a 'Public Sub Dispose()'");
                }
                self.check_block_noscope(&mut u.body);
                self.pop();
            }
            StmtKind::Throw(e) => {
                self.check_expr(e, None);
                if !matches!(e.ty, Ty::Exception | Ty::Unknown) {
                    let t = e.ty.clone();
                    self.err_hint("NVB2061", e.span, format!("cannot throw a value of type '{}'", t), "throw an exception object: Throw New Exception(\"message\")");
                }
            }
            StmtKind::Func(_) | StmtKind::Module(_) | StmtKind::Namespace(_) | StmtKind::Class(_) | StmtKind::Enum(_) | StmtKind::Delegate(_) => {
                self.err("NVB2013", span, "Sub/Function/Module/Namespace can only be declared at the top level, in a Module or in a Namespace");
            }
        }
    }

    fn check_comparable(&mut self, a: &Ty, b: &Ty, span: Span, ordered: bool) {
        if matches!(a, Ty::Unknown) || matches!(b, Ty::Unknown) {
            return;
        }
        let ok = if a.is_numeric() && b.is_numeric() {
            true
        } else if ordered {
            a == b && matches!(a, Ty::String | Ty::Char)
        } else {
            a == b || (a.is_nullable() && b.is_nullable())
        };
        if !ok {
            self.err("NVB2024", span, format!("cannot compare '{}' with '{}'", a, b));
        }
    }

    fn check_assign(&mut self, target: &mut Expr, op: &mut AssignOp, value: &mut Expr, span: Span) {
        // compound assignment: x op= v  =>  x = x op v
        if *op != AssignOp::Set {
            let bop = match op {
                AssignOp::Add => BinOp::Add,
                AssignOp::Sub => BinOp::Sub,
                AssignOp::Mul => BinOp::Mul,
                AssignOp::Div => BinOp::Div,
                _ => BinOp::Concat,
            };
            let v = take(value);
            *value = Expr::new(ExprKind::Binary(bop, Box::new(target.clone()), Box::new(v)), span);
            *op = AssignOp::Set;
        }
        // resolve target
        let tspan = target.span;
        match take(target).kind {
            ExprKind::Ident(name) => {
                if self.lookup_var(&name).is_none() {
                    let mut probe = Expr::new(ExprKind::Ident(name.clone()), tspan);
                    if self.implicit_member(&mut probe, &name).is_some() {
                        if let ExprKind::Global(k) = &probe.kind {
                            if self.globals.get(k).map_or(false, |g| g.is_const) {
                                self.err("NVB2022", tspan, format!("cannot assign to constant '{}'", name));
                            }
                        }
                        let ty = probe.ty.clone();
                        self.check_expr(value, Some(&ty));
                        self.coerce(value, &ty);
                        *target = probe;
                        return;
                    }
                }
                if let Some(v) = self.lookup_var(&name).cloned() {
                    if v.is_const {
                        self.err("NVB2022", tspan, format!("cannot assign to constant '{}'", name));
                    }
                    *target = Expr { kind: ExprKind::Ident(name.clone()), span: tspan, ty: v.ty.clone() };
                    self.check_expr(value, Some(&v.ty));
                    self.coerce(value, &v.ty);
                    if let Some(vi) = self.find_var_mut(&name) {
                        vi.narrowed = false;
                    }
                } else if let Some(k) = self.global_key(&name) {
                    let g = self.globals[&k].clone();
                    if g.is_const {
                        self.err("NVB2022", tspan, format!("cannot assign to constant '{}'", name));
                    }
                    *target = Expr { kind: ExprKind::Global(k.clone()), span: tspan, ty: g.ty.clone() };
                    self.check_expr(value, Some(&g.ty));
                    self.coerce(value, &g.ty);
                    self.narrowed_globals.remove(&k);
                } else {
                    self.err("NVB2001", tspan, format!("undeclared identifier '{}'", name));
                    self.check_expr(value, None);
                }
            }
            ExprKind::Member(obj, name, _) => {
                // `Module.Variable = value`
                let probe = Expr::new(ExprKind::Member(obj, name.clone(), false), tspan);
                let mut probe = probe;
                self.check_expr(&mut probe, None);
                if let ExprKind::Global(k) = &probe.kind {
                    let g = self.globals[k].clone();
                    if g.is_const {
                        self.err("NVB2022", tspan, format!("cannot assign to constant '{}'", name));
                    }
                    self.check_expr(value, Some(&g.ty));
                    self.coerce(value, &g.ty);
                    *target = probe;
                } else if matches!(&probe.kind, ExprKind::Prop(o, p, _) if matches!(o.ty, Ty::Class(_)) || matches!(&o.ty, Ty::Native(n) if native_prop_settable(n, p))) {
                    let ty = probe.ty.clone();
                    self.check_expr(value, Some(&ty));
                    self.coerce(value, &ty);
                    *target = probe;
                } else {
                    if !matches!(probe.ty, Ty::Unknown) {
                        self.err("NVB2023", tspan, format!("'{}' cannot be assigned to", name));
                    }
                    self.check_expr(value, None);
                }
            }
            ExprKind::Call(callee, args) => {
                let mut probe = Expr::new(ExprKind::Call(callee, args), tspan);
                self.check_expr(&mut probe, None);
                match probe.kind {
                    ExprKind::Index(..) => {
                        if matches!(&probe.kind, ExprKind::Index(o, _) if matches!(o.ty, Ty::String)) {
                            self.err("NVB2023", tspan, "strings are immutable; characters cannot be assigned");
                        }
                        let ty = probe.ty.clone();
                        self.check_expr(value, Some(&ty));
                        self.coerce(value, &ty);
                        *target = probe;
                    }
                    _ => {
                        if !matches!(probe.ty, Ty::Unknown) {
                            self.err("NVB2023", tspan, "this expression cannot be assigned to");
                        }
                        self.check_expr(value, None);
                    }
                }
            }
            _ => {
                self.err("NVB1020", tspan, "invalid assignment target");
                self.check_expr(value, None);
            }
        }
    }

    // ---------------------------------------------------------------- expressions
    fn classify(&self, e: &Expr) -> Option<PathKind> {
        match &e.kind {
            ExprKind::Ident(n) => {
                if self.lookup_var(n).is_some() || self.global_key(n).is_some() {
                    return None;
                }
                let l = lower(n);
                if l == "nvb" || self.namespaces.contains(&l) {
                    return Some(PathKind::Namespace);
                }
                if self.modules.contains_key(&l) {
                    return Some(PathKind::Module(l));
                }
                if self.classes.contains_key(&l) {
                    return Some(PathKind::UserClass(l));
                }
                if self.enums.contains_key(&l) {
                    return Some(PathKind::Enum(l));
                }
                canonical_class(n).map(PathKind::Class)
            }
            ExprKind::Member(inner, name, false) => match self.classify(inner)? {
                PathKind::Namespace => {
                    let l = lower(name);
                    if self.modules.contains_key(&l) {
                        Some(PathKind::Module(l))
                    } else if self.classes.contains_key(&l) {
                        Some(PathKind::UserClass(l))
                    } else if let Some(c) = canonical_class(name) {
                        Some(PathKind::Class(c))
                    } else if self.namespaces.contains(&l) || ["core", "io", "collections", "system", "testing", "json", "net", "gui", "graphics", "data", "web", "threading", "security"].contains(&l.as_str()) {
                        Some(PathKind::Namespace)
                    } else {
                        None
                    }
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn check_class_import(&mut self, class: &str, span: Span) {
        if let Some(ns) = class_import(class) {
            if !self.imports.contains(ns) && !self.imports.contains("nvb") {
                let proper = ns_display(ns);
                self.err_hint("NVB2004", span, format!("'{}' requires 'Imports {}'", class, proper), format!("add 'Imports {}' at the top of the file", proper));
            }
        }
    }

    fn register_delegates(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            match &s.kind {
                StmtKind::Namespace(n) => self.register_delegates(&n.members),
                StmtKind::Delegate(d) => {
                    let l = lower(&d.name);
                    if self.delegates.contains_key(&l) || self.classes.contains_key(&l) || self.enums.contains_key(&l) {
                        self.err("NVB2003", d.span, format!("'{}' is already declared", d.name));
                        continue;
                    }
                    let mut ps = Vec::new();
                    for p in &d.params {
                        match &p.ty {
                            Some(t) => {
                                let t = t.clone();
                                ps.push(self.resolve_type(&t));
                            }
                            None => {
                                self.err("NVB2010", p.span, format!("parameter '{}' needs a type", p.name));
                                ps.push(Ty::Unknown);
                            }
                        }
                    }
                    let ret = if d.is_sub {
                        Ty::Unit
                    } else {
                        match &d.ret {
                            Some(t) => {
                                let t = t.clone();
                                self.resolve_type(&t)
                            }
                            None => {
                                self.err("NVB2011", d.span, format!("delegate '{}' needs a return type", d.name));
                                Ty::Unknown
                            }
                        }
                    };
                    self.delegates.insert(l, Ty::Func(ps, Box::new(ret)));
                }
                _ => {}
            }
        }
    }

    fn finish_index_multi(&mut self, e: &mut Expr, base: Expr, args: Vec<Arg>, span: Span) -> Ty {
        // `f.Invoke(a, b)`: same as `f(a, b)`
        self.finish_index(e, base, args, span)
    }

    fn check_lambda(&mut self, e: &mut Expr, expected: Option<&Ty>) -> Ty {
        let span = e.span;
        let mut l = match take(e).kind {
            ExprKind::Lambda(l) => l,
            _ => unreachable!(),
        };
        let exp_func = match expected {
            Some(Ty::Func(ps, r)) => Some((ps.clone(), (**r).clone())),
            Some(Ty::Nullable(inner)) => match &**inner {
                Ty::Func(ps, r) => Some((ps.clone(), (**r).clone())),
                _ => None,
            },
            _ => None,
        };
        if let Some((ps, _)) = &exp_func {
            if ps.len() != l.params.len() {
                self.err("NVB2050", span, format!("this lambda takes {} parameter(s), but {} are expected here", l.params.len(), ps.len()));
            }
        }
        let mut ptys = Vec::new();
        for (i, p) in l.params.iter().enumerate() {
            let ty = match &p.ty {
                Some(t) => {
                    let t = t.clone();
                    self.resolve_type(&t)
                }
                None => match exp_func.as_ref().and_then(|(ps, _)| ps.get(i)) {
                    Some(t) if !matches!(t, Ty::Unknown) => t.clone(),
                    _ => {
                        self.err_hint("NVB2010", p.span, format!("lambda parameter '{}' needs a type", p.name), format!("write '{} As <Type>'", p.name));
                        Ty::Unknown
                    }
                },
            };
            ptys.push(ty);
        }
        let explicit_ret = l.ret.clone().map(|t| self.resolve_type(&t));
        let expected_ret = exp_func.as_ref().map(|(_, r)| r.clone()).filter(|r| !matches!(r, Ty::Unknown));
        let infer = !l.is_sub && explicit_ret.is_none() && expected_ret.is_none();
        let ret_ctx = if l.is_sub {
            Ty::Unit
        } else {
            explicit_ret.clone().or(expected_ret.clone()).unwrap_or(Ty::Unknown)
        };
        let saved_func = self.func.take();
        let saved_loops = std::mem::take(&mut self.loops);
        self.func = Some(FuncCtx { ret: ret_ctx.clone(), is_async: false, is_sub: l.is_sub, infer, rets: Vec::new() });
        self.push();
        for (p, ty) in l.params.iter().zip(ptys.clone()) {
            self.declare_local(&p.name, p.span, ty, false);
        }
        self.check_block_noscope(&mut l.body);
        self.pop();
        let ctx = self.func.take();
        self.func = saved_func;
        self.loops = saved_loops;
        let ret_ty = if l.is_sub {
            Ty::Unit
        } else if infer {
            let rets = ctx.map(|c| c.rets).unwrap_or_default();
            match rets.split_first() {
                None => {
                    self.err_hint("NVB2012", span, "cannot infer the return type of this lambda: it never returns a value", "declare it: Function(x As Integer) As Integer");
                    Ty::Unknown
                }
                Some((first, rest)) => {
                    let mut t = first.clone();
                    for r in rest {
                        if *r == t || matches!(r, Ty::Unknown) {
                            continue;
                        }
                        if t.is_numeric() && r.is_numeric() {
                            t = promote(&t, r);
                        } else {
                            self.err("NVB2012", span, format!("the Return statements of this lambda have different types ('{}' and '{}')", t, r));
                            break;
                        }
                    }
                    t
                }
            }
        } else {
            ret_ctx
        };
        l.param_tys = ptys.clone();
        l.ret_ty = ret_ty.clone();
        let ty = Ty::Func(ptys, Box::new(ret_ty));
        e.kind = ExprKind::Lambda(l);
        e.ty = ty.clone();
        ty
    }

    fn type_key(&self, t: &Ty) -> Option<String> {
        Some(match t {
            Ty::Class(n) => lower(n),
            Ty::Integer => "integer".into(),
            Ty::Long => "long".into(),
            Ty::Short => "short".into(),
            Ty::Byte => "byte".into(),
            Ty::Single => "single".into(),
            Ty::Double => "double".into(),
            Ty::String => "string".into(),
            Ty::Boolean => "boolean".into(),
            Ty::Char => "char".into(),
            Ty::Exception => "exception".into(),
            _ => return None,
        })
    }

    fn check_await(&mut self, e: &mut Expr) -> Ty {
        let span = e.span;
        let mut inner = match take(e).kind {
            ExprKind::Await(i) => i,
            _ => unreachable!(),
        };
        self.check_expr(&mut inner, None);
        // no function context means top-level code, where Await is allowed
        if self.func.as_ref().map_or(false, |f| !f.is_async) {
            self.err_hint("NVB2092", span, "'Await' is only allowed in an Async Sub, an Async Function or top-level code", "add 'Async' to the declaration");
        }
        let ty = match inner.ty.clone() {
            Ty::Task(t) => *t,
            Ty::Unknown => Ty::Unknown,
            other => {
                self.err_hint("NVB2087", span, format!("'Await' needs a Task, found '{}'", other), "call an Async function or a method that returns Task");
                Ty::Unknown
            }
        };
        e.kind = ExprKind::BuiltinCall("Task.Await".to_string(), vec![*inner]);
        e.ty = ty.clone();
        ty
    }

    fn task_member(&mut self, e: &mut Expr, obj: Box<Expr>, inner: Ty, name: &str, span: Span) -> Ty {
        let lname = lower(name);
        let (kind, ty) = match lname.as_str() {
            "result" => {
                if matches!(inner, Ty::Unit) {
                    self.err("NVB2001", span, "a Task without a result has no 'Result'");
                }
                (ExprKind::Prop(obj, lname, false), inner)
            }
            "iscompleted" | "isfaulted" => (ExprKind::Prop(obj, lname, false), Ty::Boolean),
            "wait" => (ExprKind::MethodCall(obj, lname, vec![], false), Ty::Unit),
            _ => {
                self.err("NVB2001", span, format!("Task has no member '{}'", name));
                (ExprKind::Prop(obj, lname, false), Ty::Unknown)
            }
        };
        e.kind = kind;
        e.ty = ty.clone();
        ty
    }

    fn check_typeof(&mut self, e: &mut Expr) -> Ty {
        let span = e.span;
        let (mut obj, tr) = match take(e).kind {
            ExprKind::TypeOf(o, t) => (o, t),
            _ => unreachable!(),
        };
        self.check_expr(&mut obj, None);
        let target = self.resolve_type(&tr);
        let ok_src = matches!(obj.ty.strip_nullable(), Ty::Class(_) | Ty::Object | Ty::Variant | Ty::Unknown | Ty::Exception);
        if !ok_src {
            self.err_hint("NVB2084", obj.span, format!("TypeOf needs an object or Object value, found '{}'", obj.ty), "declare the variable 'As Object' to test any value");
        }
        let key = self.type_key(&target);
        if key.is_none() && !matches!(target, Ty::Unknown) {
            self.err("NVB2084", tr.span, format!("TypeOf cannot test for type '{}'", target));
        }
        let key_expr = Expr { kind: ExprKind::Str(key.unwrap_or_default()), span, ty: Ty::String };
        e.kind = ExprKind::BuiltinCall("TypeOf".to_string(), vec![*obj, key_expr]);
        e.ty = Ty::Boolean;
        Ty::Boolean
    }

    fn check_cast(&mut self, e: &mut Expr) -> Ty {
        let span = e.span;
        let (mut obj, tr, is_try) = match take(e).kind {
            ExprKind::Cast(o, t, k) => (o, t, k),
            _ => unreachable!(),
        };
        self.check_expr(&mut obj, None);
        let target = self.resolve_type(&tr);
        let src = obj.ty.clone();
        if matches!(src, Ty::Unknown) || matches!(target, Ty::Unknown) {
            e.kind = ExprKind::BuiltinCall("CastCheck".to_string(), vec![*obj]);
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        }
        // conversions between simple types
        let conv = match &target {
            Ty::Integer => Some("CInt"),
            Ty::Long => Some("CLng"),
            Ty::Short => Some("CShort"),
            Ty::Byte => Some("CByte"),
            Ty::Single => Some("CSng"),
            Ty::Double => Some("CDbl"),
            Ty::String => Some("CStr"),
            Ty::Boolean => Some("CBool"),
            _ => None,
        };
        if let Some(f) = conv {
            if is_try {
                self.err_hint("NVB2084", span, format!("TryCast cannot convert to '{}'", target), "TryCast works with class and interface types; use CType for value conversions");
            }
            if matches!(src, Ty::Unit | Ty::Nullable(_)) {
                self.err("NVB2084", span, format!("cannot convert '{}' to '{}'", src, target));
            }
            e.kind = ExprKind::BuiltinCall(f.to_string(), vec![*obj]);
            e.ty = target.clone();
            return target;
        }
        let Ty::Class(tn) = &target else {
            self.err("NVB2084", tr.span, format!("cannot cast to '{}'", target));
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        };
        let related = match src.strip_nullable() {
            Ty::Class(sn) => self.class_conforms(sn, tn) || self.class_conforms(tn, sn) || self.classes.get(&lower(sn)).map_or(false, |i| i.is_interface) || self.classes.get(&lower(tn)).map_or(false, |i| i.is_interface),
            Ty::Object | Ty::Variant => true,
            _ => false,
        };
        if !related {
            self.err("NVB2084", span, format!("cannot cast '{}' to '{}': the types are unrelated", src, target));
        }
        let key = Expr { kind: ExprKind::Str(lower(tn)), span, ty: Ty::String };
        let result = if is_try || src.is_nullable() { Ty::Nullable(Box::new(target.clone())) } else { target.clone() };
        e.kind = ExprKind::BuiltinCall(if is_try { "TryCast" } else { "CastCheck" }.to_string(), vec![*obj, key]);
        e.ty = result.clone();
        result
    }

    /// Wrap an enum-typed expression so that it prints as its member name.
    fn enum_text(&mut self, e: &mut Expr) {
        if let Ty::Enum(n) = &e.ty {
            let l = lower(n);
            let span = e.span;
            let inner = take(e);
            let name_arg = Expr { kind: ExprKind::Str(l), span, ty: Ty::String };
            *e = Expr { kind: ExprKind::BuiltinCall("Enum.ToString".to_string(), vec![name_arg, inner]), span, ty: Ty::String };
        }
    }

    fn register_enums(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            match &s.kind {
                StmtKind::Namespace(n) => self.register_enums(&n.members),
                StmtKind::Enum(d) => {
                    let l = lower(&d.name);
                    if self.enums.contains_key(&l) {
                        self.err("NVB2003", d.span, format!("'{}' is already declared", d.name));
                        continue;
                    }
                    if let Some(u) = &d.underlying {
                        if !matches!(lower(&u.name).as_str(), "integer" | "long" | "short" | "byte") {
                            self.err("NVB2002", u.span, "the underlying type of an Enum must be an integer type");
                        }
                    }
                    let mut members: Vec<(String, String, i64)> = Vec::new();
                    let mut next: i64 = 0;
                    for m in &d.members {
                        let value = match &m.value {
                            Some(Expr { kind: ExprKind::Int(v), .. }) => *v,
                            Some(other) => {
                                self.err("NVB2023", other.span, "an Enum member value must be an integer literal");
                                next
                            }
                            None => next,
                        };
                        if value < i32::MIN as i64 || value > i32::MAX as i64 {
                            self.err("NVB2023", m.span, "an Enum member value must fit in 32 bits");
                        }
                        let ml = lower(&m.name);
                        if members.iter().any(|x| x.0 == ml) {
                            self.err("NVB2003", m.span, format!("enum member '{}' is already declared", m.name));
                        }
                        members.push((ml, m.name.clone(), value));
                        next = if d.flags {
                            if value <= 0 { 1 } else { value.saturating_mul(2) }
                        } else {
                            value + 1
                        };
                    }
                    self.enums.insert(l, EnumInfo { name: d.name.clone(), flags: d.flags, members });
                }
                _ => {}
            }
        }
    }

    /// `EnumName.Parse("Member")` and `EnumName.FromValue(n)`.
    fn enum_static_call(&mut self, e: &mut Expr, le: &str, name: &str, args: Vec<Arg>, span: Span) -> Ty {
        let ei = self.enums[le].clone();
        let ty = Ty::Enum(ei.name.clone());
        let mut vals: Vec<Expr> = args.into_iter().map(|a| a.value).collect();
        for v in vals.iter_mut() {
            self.check_expr(v, None);
        }
        match (lower(name).as_str(), vals.len()) {
            ("parse", 1) => {
                let mut a = vals.remove(0);
                self.coerce(&mut a, &Ty::String);
                let name_arg = Expr { kind: ExprKind::Str(le.to_string()), span, ty: Ty::String };
                e.kind = ExprKind::BuiltinCall("Enum.Parse".to_string(), vec![name_arg, a]);
                e.ty = ty.clone();
                ty
            }
            ("fromvalue", 1) => {
                let mut a = vals.remove(0);
                self.coerce(&mut a, &Ty::Integer);
                e.kind = ExprKind::Convert(Box::new(a), ty.clone());
                e.ty = ty.clone();
                ty
            }
            _ => {
                self.err("NVB2001", span, format!("enum '{}' has no function '{}' taking {} argument(s) (available: Parse, FromValue)", ei.name, name, vals.len()));
                e.ty = Ty::Unknown;
                Ty::Unknown
            }
        }
    }

    fn check_expr(&mut self, e: &mut Expr, expected: Option<&Ty>) -> Ty {

        let ty = match &mut e.kind {
            ExprKind::Int(v) => {
                if *v >= i32::MIN as i64 && *v <= i32::MAX as i64 { Ty::Integer } else { Ty::Long }
            }
            ExprKind::Float(_) => Ty::Double,
            ExprKind::Str(_) => Ty::String,
            ExprKind::Char(_) => Ty::Char,
            ExprKind::Bool(_) => Ty::Boolean,
            ExprKind::Nothing => Ty::Null,
            ExprKind::Interp(parts) => {
                for p in parts.iter_mut() {
                    if let InterpPart::Expr(x) = p {
                        self.check_expr(x, None);
                        self.enum_text(x);
                        if matches!(x.ty, Ty::Unit) {
                            self.err("NVB2032", x.span, "this expression does not return a value");
                        }
                    }
                }
                Ty::String
            }
            ExprKind::Ident(_) => return self.check_ident(e),
            ExprKind::Unary(..) => return self.check_unary(e),
            ExprKind::Binary(..) => return self.check_binary(e),
            ExprKind::Member(..) => return self.check_member(e),
            ExprKind::Call(..) => return self.check_call(e),
            ExprKind::ArrayLit(..) => return self.check_array_lit(e, expected),
            ExprKind::New(..) => return self.check_new(e),
            ExprKind::Lambda(..) => return self.check_lambda(e, expected),
            ExprKind::TypeOf(..) => return self.check_typeof(e),
            ExprKind::Await(..) => return self.check_await(e),
            ExprKind::Cast(..) => return self.check_cast(e),
            // already resolved
            _ => e.ty.clone(),
        };
        e.ty = ty.clone();
        ty
    }

    fn check_ident(&mut self, e: &mut Expr) -> Ty {
        let span = e.span;
        let name = match &e.kind {
            ExprKind::Ident(n) => n.clone(),
            _ => unreachable!(),
        };
        if let Some(v) = self.lookup_var(&name) {
            let ty = if v.narrowed { v.ty.strip_nullable().clone() } else { v.ty.clone() };
            e.ty = ty.clone();
            return ty;
        }
        if let Some(ty) = self.implicit_member(e, &name) {
            return ty;
        }
        if let Some(k) = self.global_key(&name) {
            let mut ty = self.globals[&k].ty.clone();
            if self.narrowed_globals.contains(&k) {
                ty = ty.strip_nullable().clone();
            }
            e.kind = ExprKind::Global(k);
            e.ty = ty.clone();
            return ty;
        }
        if let Some(k) = self.func_key(&name) {
            let sig = self.funcs[&k].clone();
            return match self.build_user_call(&sig, vec![], span) {
                Some(args) => {
                    e.kind = ExprKind::FuncCall(sig.qname.clone(), args);
                    e.ty = sig.ret.clone();
                    sig.ret
                }
                None => {
                    e.ty = Ty::Unknown;
                    Ty::Unknown
                }
            };
        }
        if let Some(sig) = builtin_sig(&name) {
            if !name.contains('.') && sig.params.iter().all(|p| p.optional) {
                e.kind = ExprKind::BuiltinCall(sig.name.to_string(), vec![]);
                e.ty = sig.ret.clone();
                return sig.ret;
            }
        }
        self.err("NVB2001", span, format!("undeclared identifier '{}'", name));
        e.ty = Ty::Unknown;
        Ty::Unknown
    }

    fn check_unary(&mut self, e: &mut Expr) -> Ty {
        let (op, mut inner) = match take(e).kind {
            ExprKind::Unary(op, i) => (op, i),
            _ => unreachable!(),
        };
        let span = e.span;
        self.check_expr(&mut inner, None);
        let it = inner.ty.clone();
        let ty = if matches!(it, Ty::Unknown) {
            Ty::Unknown
        } else {
            match op {
                UnOp::Neg | UnOp::Plus => {
                    if it == Ty::TimeSpan {
                        Ty::TimeSpan
                    } else if it.is_numeric() {
                        let r = promote(&it, &it);
                        self.convert_to(&mut inner, &r);
                        r
                    } else {
                        self.err("NVB2024", span, format!("operator '-' cannot be applied to '{}'", it));
                        Ty::Unknown
                    }
                }
                UnOp::Not => {
                    if it == Ty::Boolean || it.is_integral() {
                        it
                    } else {
                        self.err("NVB2024", span, format!("operator 'Not' cannot be applied to '{}'", it));
                        Ty::Unknown
                    }
                }
            }
        };
        e.kind = ExprKind::Unary(op, inner);
        e.ty = ty.clone();
        ty
    }

    fn check_binary(&mut self, e: &mut Expr) -> Ty {
        let span = e.span;
        let (op, mut l, mut r) = match take(e).kind {
            ExprKind::Binary(op, l, r) => (op, l, r),
            _ => unreachable!(),
        };
        self.check_expr(&mut l, None);
        if op == BinOp::Concat {
            self.enum_text(&mut l);
        }
        match op {
            BinOp::AndAlso | BinOp::OrElse => {
                let (t, f) = null_facts(&l);
                let saved = self.narrow(if op == BinOp::AndAlso { &t } else { &f });
                self.check_expr(&mut r, None);
                self.restore(saved);
            }
            _ => {
                self.check_expr(&mut r, None);
                if op == BinOp::Concat {
                    self.enum_text(&mut r);
                }
            }
        }
        let ty = self.bin_type(op, &mut l, &mut r, span);
        e.kind = ExprKind::Binary(op, l, r);
        e.ty = ty.clone();
        if ty == Ty::Single && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Mod) {
            // keep single precision: wrap with an explicit rounding conversion
            let inner = take(e);
            let mut inner = inner;
            inner.ty = Ty::Double;
            *e = Expr { kind: ExprKind::Convert(Box::new(inner), Ty::Single), span, ty: Ty::Single };
        }
        ty
    }

    fn bin_type(&mut self, op: BinOp, l: &mut Expr, r: &mut Expr, span: Span) -> Ty {
        let (lt, rt) = (l.ty.clone(), r.ty.clone());
        if matches!(lt, Ty::Unit) || matches!(rt, Ty::Unit) {
            self.err("NVB2032", span, "this expression does not return a value");
            return Ty::Unknown;
        }
        if matches!(lt, Ty::Unknown) || matches!(rt, Ty::Unknown) {
            return match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::AndAlso | BinOp::OrElse => Ty::Boolean,
                BinOp::Concat => Ty::String,
                _ => Ty::Unknown,
            };
        }
        let sym = |op: BinOp| match op {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::IntDiv => "\\",
            BinOp::Mod => "Mod",
            BinOp::Pow => "^",
            BinOp::Concat => "&",
            BinOp::Eq => "=",
            BinOp::Ne => "<>",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "And",
            BinOp::Or => "Or",
            BinOp::Xor => "Xor",
            BinOp::AndAlso => "AndAlso",
            BinOp::OrElse => "OrElse",
            BinOp::Coalesce => "??",
        };
        let bad = |this: &mut Self| {
            this.err("NVB2024", span, format!("operator '{}' cannot be applied to '{}' and '{}'", sym(op), lt, rt));
            Ty::Unknown
        };
        if lt.is_nullable() && !matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Concat | BinOp::Coalesce) {
            self.err_hint("NVB2031", l.span, format!("'{}' may be Nothing", lt), "check it first with 'If x <> Nothing Then', or provide a default with '??'");
            return Ty::Unknown;
        }
        if rt.is_nullable() && !matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Concat | BinOp::Coalesce) {
            self.err_hint("NVB2031", r.span, format!("'{}' may be Nothing", rt), "check it first with 'If x <> Nothing Then', or provide a default with '??'");
            return Ty::Unknown;
        }
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::IntDiv | BinOp::Mod | BinOp::Pow => {
                if op == BinOp::Add && lt == Ty::String && rt == Ty::String {
                    return Ty::String;
                }
                if let Some(t) = self.temporal_op(op, &lt, &rt) {
                    return t;
                }
                if !lt.is_numeric() || !rt.is_numeric() {
                    return bad(self);
                }
                let res = match op {
                    BinOp::Div | BinOp::Pow => Ty::Double,
                    BinOp::IntDiv => {
                        if !lt.is_integral() || !rt.is_integral() {
                            self.err_hint("NVB2024", span, format!("operator '\\' needs integer operands, found '{}' and '{}'", lt, rt), "use '/' for floating-point division");
                            return Ty::Unknown;
                        }
                        promote(&lt, &rt)
                    }
                    _ => promote(&lt, &rt),
                };
                self.convert_to(l, &res);
                self.convert_to(r, &res);
                res
            }
            BinOp::Concat => Ty::String,
            BinOp::Eq | BinOp::Ne => {
                let ok = (lt.is_numeric() && rt.is_numeric())
                    || lt == rt
                    || self.is_assignable(&lt, &rt)
                    || self.is_assignable(&rt, &lt)
                    || (lt.is_nullable() && rt.is_nullable())
                    || (matches!(lt, Ty::Null) && !matches!(rt, Ty::Null) && rt.is_nullable())
                    || matches!(lt, Ty::Object | Ty::Variant)
                    || matches!(rt, Ty::Object | Ty::Variant);
                if !ok {
                    return bad(self);
                }
                if lt.is_nullable() && rt.is_nullable() {
                    // fine
                }
                Ty::Boolean
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let ok = (lt.is_numeric() && rt.is_numeric()) || (lt == rt && matches!(lt, Ty::String | Ty::Char | Ty::Enum(_) | Ty::DateTime | Ty::TimeSpan));
                if !ok {
                    return bad(self);
                }
                Ty::Boolean
            }
            BinOp::And | BinOp::Or | BinOp::Xor => {
                if lt == Ty::Boolean && rt == Ty::Boolean {
                    Ty::Boolean
                } else if lt == rt && matches!(lt, Ty::Enum(_)) {
                    lt.clone()
                } else if lt.is_integral() && rt.is_integral() {
                    let res = promote(&lt, &rt);
                    self.convert_to(l, &res);
                    self.convert_to(r, &res);
                    res
                } else {
                    bad(self)
                }
            }
            BinOp::AndAlso | BinOp::OrElse => {
                if lt == Ty::Boolean && rt == Ty::Boolean { Ty::Boolean } else { bad(self) }
            }
            BinOp::Coalesce => match &lt {
                Ty::Nullable(inner) => {
                    let inner = (**inner).clone();
                    if self.coerce(r, &inner) { inner } else { Ty::Unknown }
                }
                Ty::Null => rt,
                _ => {
                    self.err_hint("NVB2033", span, format!("the left side of '??' must be nullable, found '{}'", lt), "declare the variable with a nullable type such as 'String?'");
                    Ty::Unknown
                }
            },
        }
    }

    fn check_array_lit(&mut self, e: &mut Expr, expected: Option<&Ty>) -> Ty {
        let span = e.span;
        let mut items = match take(e).kind {
            ExprKind::ArrayLit(i) => i,
            _ => unreachable!(),
        };
        let elem_expected = match expected {
            Some(Ty::Array(t)) => Some((**t).clone()),
            Some(Ty::Nullable(inner)) => match &**inner {
                Ty::Array(t) => Some((**t).clone()),
                _ => None,
            },
            _ => None,
        };
        for it in items.iter_mut() {
            self.check_expr(it, elem_expected.as_ref());
        }
        let elem = if let Some(t) = elem_expected {
            for it in items.iter_mut() {
                self.coerce(it, &t);
            }
            t
        } else if items.is_empty() {
            self.err_hint("NVB2016", span, "cannot infer the element type of an empty array", "declare the type: 'Dim a As Array<Integer> = []'");
            Ty::Unknown
        } else {
            let mut t = items[0].ty.clone();
            if items.iter().all(|i| i.ty.is_numeric()) {
                for it in items.iter() {
                    if it.ty.rank() > t.rank() {
                        t = it.ty.clone();
                    }
                }
                let tt = t.clone();
                for it in items.iter_mut() {
                    self.convert_to(it, &tt);
                }
            } else {
                for it in items.iter() {
                    if it.ty != t && !matches!(it.ty, Ty::Unknown) {
                        self.err("NVB2020", it.span, format!("array elements must share one type; found '{}' and '{}'", t, it.ty));
                        break;
                    }
                }
            }
            t
        };
        let ty = Ty::Array(Box::new(elem));
        e.kind = ExprKind::ArrayLit(items);
        e.ty = ty.clone();
        ty
    }

    fn check_new(&mut self, e: &mut Expr) -> Ty {
        let span = e.span;
        let (tr, args) = match take(e).kind {
            ExprKind::New(t, a) => (t, a),
            _ => unreachable!(),
        };
        let ty = self.resolve_type(&tr);
        if matches!(ty, Ty::Class(_)) {
            return self.new_class(e, ty, args, span);
        }
        if let Ty::Native(n) = &ty {
            let n = n.clone();
            return match native_ctor_sig(&n) {
                Some(sig) => {
                    let (out, _) = self.check_builtin_args(&sig, args, span);
                    e.kind = ExprKind::NewObj(format!("native:{}", n), out);
                    e.ty = ty.clone();
                    ty
                }
                None => {
                    self.err("NVB2017", span, format!("'New' cannot create a value of type '{}'", n));
                    for mut a in args {
                        self.check_expr(&mut a.value, None);
                    }
                    e.ty = Ty::Unknown;
                    Ty::Unknown
                }
            };
        }
        let mut out_args = Vec::new();
        let name;
        match &ty {
            Ty::List(_) => {
                name = "list".to_string();
                if !args.is_empty() {
                    self.err("NVB2050", span, "'New List' takes no arguments");
                }
            }
            Ty::Set(_) | Ty::Queue(_) | Ty::Stack(_) => {
                name = "list".to_string();
                if !args.is_empty() {
                    self.err("NVB2050", span, "a collection constructor takes no arguments");
                }
            }
            Ty::Dict(..) => {
                name = "dictionary".to_string();
                if !args.is_empty() {
                    self.err("NVB2050", span, "'New Dictionary' takes no arguments");
                }
            }
            Ty::Array(_) => {
                name = "array".to_string();
                if args.len() != 1 {
                    self.err_hint("NVB2050", span, "'New Array' needs the length as its only argument", "e.g. New Array<Integer>(10)");
                }
                for mut a in args {
                    self.check_expr(&mut a.value, None);
                    self.coerce(&mut a.value, &Ty::Integer);
                    out_args.push(a.value);
                }
            }
            Ty::Exception => {
                name = format!("exception:{}", tr.name);
                if args.len() > 1 {
                    self.err("NVB2050", span, "an exception takes at most one argument (the message)");
                }
                for mut a in args {
                    self.check_expr(&mut a.value, None);
                    self.coerce(&mut a.value, &Ty::String);
                    out_args.push(a.value);
                }
            }
            Ty::Unknown => name = String::new(),
            other => {
                let o = other.clone();
                self.err("NVB2017", span, format!("'New' cannot create a value of type '{}'", o));
                name = String::new();
            }
        }
        e.kind = ExprKind::NewObj(name, out_args);
        e.ty = ty.clone();
        ty
    }

    fn check_member(&mut self, e: &mut Expr) -> Ty {
        let span = e.span;
        let (mut obj, name, nullc) = match take(e).kind {
            ExprKind::Member(o, n, nc) => (o, n, nc),
            _ => unreachable!(),
        };
        if matches!(&obj.kind, ExprKind::Ident(n) if n.eq_ignore_ascii_case("mybase")) {
            obj = Box::new(Expr::new(ExprKind::Ident("Me".to_string()), span));
        }
        // static / module access
        match self.classify(&obj) {
            Some(PathKind::UserClass(lc)) => {
                return self.static_user_member(e, &lc, &name, None, span);
            }
            Some(PathKind::Enum(le)) => {
                let ei = self.enums[&le].clone();
                match ei.members.iter().find(|m| m.0 == lower(&name)) {
                    Some(m) => {
                        e.kind = ExprKind::Int(m.2);
                        e.ty = Ty::Enum(ei.name.clone());
                        return e.ty.clone();
                    }
                    None => {
                        self.err("NVB2001", span, format!("enum '{}' has no member '{}'", ei.name, name));
                        e.ty = Ty::Unknown;
                        return Ty::Unknown;
                    }
                }
            }
            Some(PathKind::Module(m)) => {
                let key = format!("{}.{}", m, lower(&name));
                if self.globals.contains_key(&key) {
                    let ty = self.globals[&key].ty.clone();
                    e.kind = ExprKind::Global(key);
                    e.ty = ty.clone();
                    return ty;
                }
                if self.funcs.contains_key(&key) {
                    let sig = self.funcs[&key].clone();
                    if sig.private && self.cur_module.as_deref() != Some(m.as_str()) {
                        self.err("NVB2005", span, format!("'{}' is Private and cannot be accessed from here", sig.display));
                    }
                    return match self.build_user_call(&sig, vec![], span) {
                        Some(a) => {
                            e.kind = ExprKind::FuncCall(sig.qname.clone(), a);
                            e.ty = sig.ret.clone();
                            sig.ret
                        }
                        None => Ty::Unknown,
                    };
                }
                self.err("NVB2001", span, format!("module '{}' has no member '{}'", self.modules[&m], name));
                e.ty = Ty::Unknown;
                return Ty::Unknown;
            }
            Some(PathKind::Class(c)) => {
                self.check_class_import(c, span);
                let full = format!("{}.{}", c, name);
                if let Some((canon, ty)) = static_prop(&full) {
                    e.kind = ExprKind::Static(canon.to_string());
                    e.ty = ty.clone();
                    return ty;
                }
                if let Some(sig) = builtin_sig(&full) {
                    if sig.params.iter().all(|p| p.optional) {
                        e.kind = ExprKind::BuiltinCall(sig.name.to_string(), vec![]);
                        e.ty = sig.ret.clone();
                        return sig.ret;
                    }
                }
                self.err("NVB2001", span, format!("'{}' has no member '{}'", c, name));
                e.ty = Ty::Unknown;
                return Ty::Unknown;
            }
            Some(PathKind::Namespace) => {
                self.err("NVB2001", span, format!("'{}' is not a known member", name));
                e.ty = Ty::Unknown;
                return Ty::Unknown;
            }
            None => {}
        }
        self.check_expr(&mut obj, None);
        let ot = obj.ty.clone();
        let lname = lower(&name);
        if matches!(ot, Ty::Unknown) {
            e.kind = ExprKind::Prop(obj, lname, nullc);
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        }
        if let (Ty::Nullable(_), false) = (&ot, nullc) {
            self.err_hint("NVB2031", obj.span, format!("'{}' may be Nothing, so '.{}' is not allowed", ot, name), format!("use '?.{}' or check for Nothing first", name));
        }
        let recv = ot.strip_nullable().clone();
        if let Ty::Class(cn) = &recv {
            let lift = nullc && ot.is_nullable();
            let cn = cn.clone();
            return self.instance_member(e, obj, &cn, &name, nullc, lift, None, span);
        }
        if let Ty::Task(t) = &recv {
            let t = (**t).clone();
            return self.task_member(e, obj, t, &name, span);
        }
        if let Some(tn) = native_type_name(&recv) {
            let lift = nullc && ot.is_nullable();
            return self.native_member(e, obj, &tn, &name, nullc, lift, None, span);
        }
        let wrap = |t: Ty| if nullc && ot.is_nullable() { Ty::Nullable(Box::new(t)) } else { t };
        if let Some(t) = prop_sig(&recv, &lname) {
            let ty = wrap(t);
            e.kind = ExprKind::Prop(obj, lname, nullc);
            e.ty = ty.clone();
            return ty;
        }
        if let Some(ms) = method_sig(&recv, &lname) {
            if ms.min == 0 {
                let ty = wrap(ms.ret.clone());
                let rtn = ms.rt.map(|x| x.to_string()).unwrap_or(lname);
                e.kind = ExprKind::MethodCall(obj, rtn, vec![], nullc);
                e.ty = ty.clone();
                return ty;
            }
            self.err("NVB2050", span, format!("method '{}' needs arguments: use '{}(...)'", name, name));
        } else {
            self.err("NVB2001", span, format!("type '{}' has no member '{}'", recv, name));
        }
        e.kind = ExprKind::Prop(obj, lname, nullc);
        e.ty = Ty::Unknown;
        Ty::Unknown
    }

    fn check_call(&mut self, e: &mut Expr) -> Ty {
        let span = e.span;
        let (callee, args) = match take(e).kind {
            ExprKind::Call(c, a) => (*c, a),
            _ => unreachable!(),
        };
        let mut callee = callee;
        // 1. plain identifier that is not a variable
        if let ExprKind::Ident(name) = &callee.kind {
            let is_var = self.lookup_var(name).is_some() || self.global_key(name).is_some();
            if !is_var {
                let name = name.clone();
                if let Some(gk) = self.generic_key(&name) {
                    return self.call_generic(e, &gk, args, span);
                }
                let args = match self.implicit_method_call(e, &name, args, span) {
                    Ok(t) => return t,
                    Err(a) => a,
                };
                if let Some(k) = self.func_key(&name) {
                    let sig = self.funcs[&k].clone();
                    return self.finish_user_call(e, &sig, args, span);
                }
                {
                    // a field of the current class being indexed: items(i)
                    let mut probe = Expr::new(ExprKind::Ident(name.clone()), callee.span);
                    if self.implicit_member(&mut probe, &name).is_some() {
                        return self.finish_index(e, probe, args, span);
                    }
                }
                if builtin_sig(&name).map_or(false, |s| !s.name.contains('.')) {
                    return self.finish_builtin_call(e, &name, args, span);
                }
                self.err("NVB2001", callee.span, format!("undeclared function '{}'", name));
                for mut a in args {
                    self.check_expr(&mut a.value, None);
                }
                e.ty = Ty::Unknown;
                return Ty::Unknown;
            }
        }
        // 2. Member callee
        if let ExprKind::Member(obj, name, nullc) = &mut callee.kind {
            if matches!(&obj.kind, ExprKind::Ident(n) if n.eq_ignore_ascii_case("mybase")) {
                let nm = name.clone();
                return self.call_mybase(e, &nm, args, span);
            }
            match self.classify(obj) {
                Some(PathKind::UserClass(lc)) => {
                    let nm = name.clone();
                    return self.static_user_member(e, &lc, &nm, Some(args), span);
                }
                Some(PathKind::Enum(le)) => {
                    let nm = name.clone();
                    return self.enum_static_call(e, &le, &nm, args, span);
                }
                Some(PathKind::Module(m)) => {
                    let key = format!("{}.{}", m, lower(name));
                    if self.generic_funcs.contains_key(&key) {
                        return self.call_generic(e, &key, args, span);
                    }
                    if let Some(sig) = self.funcs.get(&key).cloned() {
                        if sig.private && self.cur_module.as_deref() != Some(m.as_str()) {
                            self.err("NVB2005", span, format!("'{}' is Private and cannot be accessed from here", sig.display));
                        }
                        return self.finish_user_call(e, &sig, args, span);
                    }
                    self.err("NVB2001", span, format!("module '{}' has no function '{}'", self.modules[&m], name));
                    for mut a in args {
                        self.check_expr(&mut a.value, None);
                    }
                    e.ty = Ty::Unknown;
                    return Ty::Unknown;
                }
                Some(PathKind::Class(c)) => {
                    self.check_class_import(c, span);
                    let full = format!("{}.{}", c, name);
                    if builtin_sig(&full).is_some() {
                        return self.finish_builtin_call(e, &full, args, span);
                    }
                    self.err("NVB2001", span, format!("'{}' has no function '{}'", c, name));
                    for mut a in args {
                        self.check_expr(&mut a.value, None);
                    }
                    e.ty = Ty::Unknown;
                    return Ty::Unknown;
                }
                Some(PathKind::Namespace) => {
                    self.err("NVB2001", span, format!("'{}' is not a known function", name));
                    e.ty = Ty::Unknown;
                    return Ty::Unknown;
                }
                None => {
                    // instance method call
                    let (name, nullc) = (name.clone(), *nullc);
                    let mut obj = std::mem::replace(obj, Box::new(Expr::new(ExprKind::Nothing, span)));
                    self.check_expr(&mut obj, None);
                    return self.finish_method_call(e, obj, &name, nullc, args, span);
                }
            }
        }
        // 3. indexing: expr(index)
        self.check_expr(&mut callee, None);
        self.finish_index(e, callee, args, span)
    }

    fn finish_user_call(&mut self, e: &mut Expr, sig: &FuncSig, args: Vec<Arg>, span: Span) -> Ty {
        match self.build_user_call(sig, args, span) {
            Some(a) => {
                e.kind = ExprKind::FuncCall(sig.qname.clone(), a);
                e.ty = sig.ret.clone();
                sig.ret.clone()
            }
            None => {
                e.ty = Ty::Unknown;
                Ty::Unknown
            }
        }
    }

    fn build_user_call(&mut self, sig: &FuncSig, args: Vec<Arg>, span: Span) -> Option<Vec<Expr>> {
        let n = sig.params.len();
        let mut slots: Vec<Option<Expr>> = (0..n).map(|_| None).collect();
        let mut pos = 0usize;
        let mut ok = true;
        let pa = sig.params.last().map_or(false, |p| p.param_array);
        let mut rest: Vec<Expr> = Vec::new();
        for a in args {
            let mut v = a.value;
            match a.name {
                None => {
                    if pa && pos >= n - 1 {
                        self.check_expr(&mut v, None);
                        rest.push(v);
                        pos += 1;
                        continue;
                    }
                    if pos >= n {
                        self.err("NVB2050", v.span, format!("too many arguments for '{}' (it takes {})", sig.display, n));
                        self.check_expr(&mut v, None);
                        ok = false;
                        continue;
                    }
                    let pty = sig.params[pos].ty.clone();
                    self.check_expr(&mut v, Some(&pty));
                    if !self.coerce(&mut v, &pty) {
                        ok = false;
                    }
                    slots[pos] = Some(v);
                    pos += 1;
                }
                Some(nm) => match sig.params.iter().position(|p| p.name.eq_ignore_ascii_case(&nm)) {
                    Some(i) => {
                        if slots[i].is_some() {
                            self.err("NVB2052", v.span, format!("argument '{}' was already given", nm));
                            ok = false;
                            continue;
                        }
                        let pty = sig.params[i].ty.clone();
                        self.check_expr(&mut v, Some(&pty));
                        if !self.coerce(&mut v, &pty) {
                            ok = false;
                        }
                        slots[i] = Some(v);
                    }
                    None => {
                        self.err("NVB2052", v.span, format!("'{}' has no parameter named '{}'", sig.display, nm));
                        ok = false;
                    }
                },
            }
        }
        if pa && slots[n - 1].is_none() {
            let pty = sig.params[n - 1].ty.clone();
            let elem = match &pty {
                Ty::Array(t) => (**t).clone(),
                _ => Ty::Unknown,
            };
            if rest.len() == 1 && rest[0].ty == pty {
                slots[n - 1] = rest.pop();
            } else {
                let span0 = rest.first().map_or(span, |x| x.span);
                for r in rest.iter_mut() {
                    if !self.coerce(r, &elem) {
                        ok = false;
                    }
                }
                slots[n - 1] = Some(Expr { kind: ExprKind::ArrayLit(rest), span: span0, ty: pty });
            }
        }
        let mut out = Vec::new();
        for (i, s) in slots.into_iter().enumerate() {
            match s {
                Some(v) => out.push(v),
                None => match &sig.params[i].default {
                    Some(d) if sig.params[i].optional => out.push(d.clone()),
                    _ => {
                        self.err("NVB2051", span, format!("missing argument '{}' in call to '{}'", sig.params[i].name, sig.display));
                        ok = false;
                    }
                },
            }
        }
        if ok { Some(out) } else { None }
    }

    fn finish_builtin_call(&mut self, e: &mut Expr, full: &str, args: Vec<Arg>, span: Span) -> Ty {
        if full.eq_ignore_ascii_case("Task.Run") {
            if args.len() != 1 {
                self.err("NVB2050", span, "'Task.Run' takes exactly one argument (a function)");
                e.ty = Ty::Unknown;
                return Ty::Unknown;
            }
            let mut v = args.into_iter().next().unwrap().value;
            self.check_expr(&mut v, None);
            let ty = match &v.ty {
                Ty::Func(ps, r) if ps.is_empty() => Ty::Task(r.clone()),
                Ty::Unknown => Ty::Unknown,
                other => {
                    let o = other.clone();
                    self.err("NVB2020", v.span, format!("Task.Run needs a function without parameters, found '{}'", o));
                    Ty::Unknown
                }
            };
            e.kind = ExprKind::BuiltinCall("Task.Run".to_string(), vec![v]);
            e.ty = ty.clone();
            return ty;
        }
        let sig = builtin_sig(full).unwrap();
        let (out, ret) = self.check_builtin_args(&sig, args, span);
        e.kind = ExprKind::BuiltinCall(sig.name.to_string(), out);
        e.ty = ret.clone();
        ret
    }

    fn finish_method_call(&mut self, e: &mut Expr, mut obj: Box<Expr>, name: &str, nullc: bool, args: Vec<Arg>, span: Span) -> Ty {
        let ot = obj.ty.clone();
        let lname = lower(name);
        if matches!(ot, Ty::Unknown) {
            for mut a in args {
                self.check_expr(&mut a.value, None);
            }
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        }
        if let (Ty::Nullable(_), false) = (&ot, nullc) {
            self.err_hint("NVB2031", obj.span, format!("'{}' may be Nothing, so '.{}' is not allowed", ot, name), format!("use '?.{}' or check for Nothing first", name));
        }
        let recv = ot.strip_nullable().clone();
        if let (Ty::Func(..), "invoke") = (&recv, lname.as_str()) {
            return self.finish_index_multi(e, *obj, args, span);
        }
        if let (Ty::Enum(_), "tostring") = (&recv, lname.as_str()) {
            let mut o = *obj;
            self.enum_text(&mut o);
            *e = o;
            return Ty::String;
        }
        if let Ty::Class(cn) = &recv {
            let lift = nullc && ot.is_nullable();
            let cn = cn.clone();
            return self.instance_member(e, obj, &cn, name, nullc, lift, Some(args), span);
        }
        if let Ty::Task(t) = &recv {
            let t = (**t).clone();
            return self.task_member(e, obj, t, name, span);
        }
        if let Some(tn) = native_type_name(&recv) {
            let lift = nullc && ot.is_nullable();
            return self.native_member(e, obj, &tn, name, nullc, lift, Some(args), span);
        }
        let wrap = |t: Ty| if nullc && ot.is_nullable() { Ty::Nullable(Box::new(t)) } else { t };
        match method_sig(&recv, &lname) {
            Some(ms) => {
                if args.len() < ms.min || args.len() > ms.params.len() {
                    let expect = if ms.min == ms.params.len() { format!("{}", ms.min) } else { format!("{} to {}", ms.min, ms.params.len()) };
                    self.err("NVB2050", span, format!("'{}' takes {} argument(s), but {} were given", name, expect, args.len()));
                }
                let mut out = Vec::new();
                for (i, a) in args.into_iter().enumerate() {
                    let mut v = a.value;
                    let pty = ms.params.get(i).cloned();
                    self.check_expr(&mut v, pty.as_ref());
                    if let Some(p) = pty {
                        self.coerce(&mut v, &p);
                    }
                    out.push(v);
                }
                let mut ret = ms.ret;
                if lname == "select" {
                    if let Some(Expr { ty: Ty::Func(_, r), .. }) = out.first() {
                        ret = Ty::List(r.clone());
                    }
                }
                let ty = wrap(ret);
                let rtn = ms.rt.map(|x| x.to_string()).unwrap_or(lname);
                e.kind = ExprKind::MethodCall(obj, rtn, out, nullc);
                e.ty = ty.clone();
                ty
            }
            None => {
                // property returning an indexable value: x.Items(0)
                if let Some(pt) = prop_sig(&recv, &lname) {
                    let prop = Expr { kind: ExprKind::Prop(obj, lname, nullc), span, ty: wrap(pt) };
                    return self.finish_index(e, prop, args, span);
                }
                self.err("NVB2001", span, format!("type '{}' has no method '{}'", recv, name));
                for mut a in args {
                    self.check_expr(&mut a.value, None);
                }
                obj.ty = Ty::Unknown;
                e.ty = Ty::Unknown;
                Ty::Unknown
            }
        }
    }

    fn finish_index(&mut self, e: &mut Expr, mut base: Expr, args: Vec<Arg>, span: Span) -> Ty {
        let bt = base.ty.clone();
        if let Ty::Func(ps, ret) = bt.strip_nullable().clone() {
            if let Ty::Nullable(_) = bt {
                self.err_hint("NVB2031", base.span, format!("'{}' may be Nothing and cannot be called", bt), "check for Nothing first");
            }
            if args.len() != ps.len() {
                self.err("NVB2050", span, format!("this {} takes {} argument(s), but {} were given", bt, ps.len(), args.len()));
            }
            let mut out = Vec::new();
            for (i, a) in args.into_iter().enumerate() {
                let mut v = a.value;
                let pty = ps.get(i).cloned();
                self.check_expr(&mut v, pty.as_ref());
                if let Some(p) = pty {
                    self.coerce(&mut v, &p);
                }
                out.push(v);
            }
            e.kind = ExprKind::CallValue(Box::new(base), out);
            e.ty = (*ret).clone();
            return (*ret).clone();
        }
        if matches!(bt, Ty::Unknown) {
            for mut a in args {
                self.check_expr(&mut a.value, None);
            }
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        }
        if args.len() != 1 || args[0].name.is_some() {
            self.err("NVB2053", span, "an index needs exactly one value");
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        }
        if let Ty::Nullable(_) = bt {
            self.err_hint("NVB2031", base.span, format!("'{}' may be Nothing and cannot be indexed", bt), "check for Nothing first");
        }
        let mut idx = args.into_iter().next().unwrap().value;
        self.check_expr(&mut idx, None);
        let (key_ty, elem) = match bt.strip_nullable() {
            Ty::Array(t) | Ty::List(t) => (Ty::Integer, (**t).clone()),
            Ty::String => (Ty::Integer, Ty::Char),
            Ty::Dict(k, v) => ((**k).clone(), (**v).clone()),
            other => {
                let o = other.clone();
                self.err_hint("NVB2001", span, format!("a value of type '{}' cannot be called or indexed", o), "only arrays, lists, dictionaries, strings and functions can be followed by '(...)'");
                e.ty = Ty::Unknown;
                return Ty::Unknown;
            }
        };
        self.coerce(&mut idx, &key_ty);
        base.ty = bt;
        e.kind = ExprKind::Index(Box::new(base), Box::new(idx));
        e.ty = elem.clone();
        elem
    }
}

pub fn check(prog: &mut Program) -> Vec<Diagnostic> {
    let mut ck = Checker {
        diags: Vec::new(),
        funcs: HashMap::new(),
        modules: HashMap::new(),
        namespaces: HashSet::new(),
        globals: HashMap::new(),
        scopes: Vec::new(),
        cur_module: None,
        func: None,
        loops: Vec::new(),
        imports: HashSet::new(),
        narrowed_globals: HashSet::new(),
        enums: HashMap::new(),
        generic_classes: HashMap::new(),
        generic_funcs: HashMap::new(),
        pending: Vec::new(),
        delegates: HashMap::new(),
        tparams: HashSet::new(),
        classes: HashMap::new(),
        cur_class: None,
        in_shared: false,
    };
    for (name, span) in &prog.imports {
        let l = lower(name);
        if UNIMPLEMENTED_NAMESPACES.contains(&l.as_str()) {
            ck.err_hint("NVB2006", *span, format!("namespace '{}' is not implemented yet in this NVB build", name), "see docs/STATUS.md for the implementation status");
        } else if !IMPLEMENTED_NAMESPACES.contains(&l.as_str()) {
            ck.err("NVB2007", *span, format!("unknown namespace '{}'", name));
        }
        ck.imports.insert(l);
    }
    let mut body = std::mem::take(&mut prog.body);
    ck.classes.insert(
        "idisposable".to_string(),
        ClassInfo {
            name: "IDisposable".to_string(),
            lname: "idisposable".to_string(),
            is_interface: true,
            is_abstract: false,
            base: None,
            interfaces: vec![],
            members: HashMap::from([(
                "dispose".to_string(),
                MemberSig {
                    name: "Dispose".to_string(),
                    lname: "dispose".to_string(),
                    ty: Ty::Unit,
                    params: vec![],
                    is_method: true,
                    access: Access::Public,
                    shared: false,
                    modifier: MethodMod::Normal,
                    owner: "idisposable".to_string(),
                    qname: "idisposable::dispose".to_string(),
                    is_const: false,
                },
            )]),
            ctor: None,
        },
    );
    ck.register_enums(&body);
    ck.register_generics(&body, None);
    ck.register_classes(&body);
    ck.register_delegates(&body);
    ck.resolve_class_headers(&mut body);
    ck.collect_class_members(&mut body);
    ck.collect(&mut body, None);
    ck.declare_globals(&mut body, None);
    ck.validate_classes(&body);
    ck.check_items(&mut body, None);
    // entry point: a parameterless `Sub Main`
    let mut mains: Vec<String> = ck
        .funcs
        .values()
        .filter(|f| f.params.is_empty() && matches!(f.ret, Ty::Unit) && (f.qname == "main" || f.qname.ends_with(".main")))
        .map(|f| f.qname.clone())
        .collect();
    mains.sort();
    if let Some(top) = mains.iter().find(|m| *m == "main") {
        prog.entry = Some(top.clone());
    } else if let Some(first) = mains.first() {
        prog.entry = Some(first.clone());
        if mains.len() > 1 {
            ck.diags.push(Diagnostic::warning("NVB2046", Span { line: 1, col: 1 }, format!("several 'Main' entry points found; using '{}'", first)));
        }
    }
    // instantiated generics: validate and check their bodies (checking may create more instances)
    let mut extra: Vec<Stmt> = Vec::new();
    while let Some((mut st, module)) = ck.pending.pop() {
        ck.validate_classes(std::slice::from_ref(&st));
        match &mut st.kind {
            StmtKind::Class(c) => ck.check_class_bodies(c),
            StmtKind::Func(f) => ck.check_func(f, module.as_deref()),
            _ => {}
        }
        extra.push(st);
    }
    body.extend(extra);
    prog.body = body;
    ck.diags
}
