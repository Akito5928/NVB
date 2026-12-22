//! Generics by monomorphization: every distinct instantiation of a generic class or
//! function becomes an ordinary class/function with substituted types.
use super::*;

pub(super) type TMap = HashMap<String, TypeRef>;

pub(super) fn subst_type(t: &TypeRef, m: &TMap) -> TypeRef {
    if t.args.is_empty() {
        if let Some(r) = m.get(&t.name.to_lowercase()) {
            let mut r = r.clone();
            r.nullable = r.nullable || t.nullable;
            r.span = t.span;
            return r;
        }
    }
    TypeRef { name: t.name.clone(), args: t.args.iter().map(|a| subst_type(a, m)).collect(), nullable: t.nullable, span: t.span }
}

fn st(t: &mut TypeRef, m: &TMap) {
    *t = subst_type(t, m);
}
fn sto(t: &mut Option<TypeRef>, m: &TMap) {
    if let Some(x) = t {
        st(x, m);
    }
}

pub(super) fn subst_stmts(ss: &mut [Stmt], m: &TMap) {
    for s in ss {
        subst_stmt(s, m);
    }
}

fn subst_stmt(s: &mut Stmt, m: &TMap) {
    match &mut s.kind {
        StmtKind::Dim(d) => {
            sto(&mut d.ty, m);
            if let Some(i) = &mut d.init {
                subst_expr(i, m);
            }
        }
        StmtKind::Assign { target, value, .. } => {
            subst_expr(target, m);
            subst_expr(value, m);
        }
        StmtKind::Expr(e) | StmtKind::Throw(e) => subst_expr(e, m),
        StmtKind::Print(a) => a.iter_mut().for_each(|e| subst_expr(e, m)),
        StmtKind::If { branches, else_body } => {
            for (c, b) in branches.iter_mut() {
                subst_expr(c, m);
                subst_stmts(b, m);
            }
            if let Some(b) = else_body {
                subst_stmts(b, m);
            }
        }
        StmtKind::Select(sel) => {
            subst_expr(&mut sel.subject, m);
            for c in sel.cases.iter_mut() {
                for it in c.items.iter_mut() {
                    match it {
                        CaseItem::Value(e) | CaseItem::Is(_, e) => subst_expr(e, m),
                        CaseItem::Range(a, b) => {
                            subst_expr(a, m);
                            subst_expr(b, m);
                        }
                    }
                }
                subst_stmts(&mut c.body, m);
            }
            if let Some(b) = &mut sel.else_body {
                subst_stmts(b, m);
            }
        }
        StmtKind::For(f) => {
            sto(&mut f.var_ty, m);
            subst_expr(&mut f.start, m);
            subst_expr(&mut f.end, m);
            if let Some(x) = &mut f.step {
                subst_expr(x, m);
            }
            subst_stmts(&mut f.body, m);
        }
        StmtKind::ForEach(f) => {
            sto(&mut f.var_ty, m);
            subst_expr(&mut f.iter, m);
            subst_stmts(&mut f.body, m);
        }
        StmtKind::While { cond, body } => {
            subst_expr(cond, m);
            subst_stmts(body, m);
        }
        StmtKind::Do(d) => {
            if let Some(c) = &mut d.cond {
                subst_expr(c, m);
            }
            subst_stmts(&mut d.body, m);
        }
        StmtKind::Using(u) => {
            sto(&mut u.decl.ty, m);
            if let Some(i) = &mut u.decl.init {
                subst_expr(i, m);
            }
            subst_stmts(&mut u.body, m);
        }
        StmtKind::Return(v) => {
            if let Some(e) = v {
                subst_expr(e, m);
            }
        }
        StmtKind::Try(t) => {
            subst_stmts(&mut t.body, m);
            for c in t.catches.iter_mut() {
                sto(&mut c.ty, m);
                subst_stmts(&mut c.body, m);
            }
            if let Some(f) = &mut t.finally {
                subst_stmts(f, m);
            }
        }
        _ => {}
    }
}

fn subst_params(ps: &mut [Param], m: &TMap) {
    for p in ps.iter_mut() {
        sto(&mut p.ty, m);
        if let Some(d) = &mut p.default {
            subst_expr(d, m);
        }
    }
}

fn subst_expr(e: &mut Expr, m: &TMap) {
    match &mut e.kind {
        ExprKind::Interp(parts) => {
            for p in parts.iter_mut() {
                if let InterpPart::Expr(x) = p {
                    subst_expr(x, m);
                }
            }
        }
        ExprKind::Unary(_, a) | ExprKind::Member(a, _, _) | ExprKind::Await(a) => subst_expr(a, m),
        ExprKind::TypeOf(a, t) | ExprKind::Cast(a, t, _) => {
            subst_expr(a, m);
            st(t, m);
        }
        ExprKind::Binary(_, a, b) => {
            subst_expr(a, m);
            subst_expr(b, m);
        }
        ExprKind::Call(c, args) => {
            subst_expr(c, m);
            args.iter_mut().for_each(|a| subst_expr(&mut a.value, m));
        }
        ExprKind::ArrayLit(v) => v.iter_mut().for_each(|x| subst_expr(x, m)),
        ExprKind::New(t, args) => {
            st(t, m);
            args.iter_mut().for_each(|a| subst_expr(&mut a.value, m));
        }
        ExprKind::Lambda(l) => {
            subst_params(&mut l.params, m);
            sto(&mut l.ret, m);
            subst_stmts(&mut l.body, m);
        }
        _ => {}
    }
}

pub(super) fn subst_func(f: &mut FuncDecl, m: &TMap) {
    subst_params(&mut f.params, m);
    sto(&mut f.ret, m);
    subst_stmts(&mut f.body, m);
}

fn subst_class(c: &mut ClassDecl, m: &TMap) {
    sto(&mut c.base, m);
    for i in c.implements.iter_mut() {
        st(i, m);
    }
    for mem in c.members.iter_mut() {
        match &mut mem.kind {
            MemberKind::Field(f) | MemberKind::Property(f) => {
                sto(&mut f.ty, m);
                if let Some(i) = &mut f.init {
                    subst_expr(i, m);
                }
            }
            MemberKind::Method(f) => subst_func(f, m),
        }
    }
}

fn tref(name: &str, args: Vec<TypeRef>) -> TypeRef {
    TypeRef { name: name.to_string(), args, nullable: false, span: Span::default() }
}

pub(super) fn ty_to_typeref(t: &Ty) -> TypeRef {
    match t {
        Ty::Nullable(i) => {
            let mut r = ty_to_typeref(i);
            r.nullable = true;
            r
        }
        Ty::Array(i) => tref("Array", vec![ty_to_typeref(i)]),
        Ty::List(i) => tref("List", vec![ty_to_typeref(i)]),
        Ty::Set(i) => tref("Set", vec![ty_to_typeref(i)]),
        Ty::Queue(i) => tref("Queue", vec![ty_to_typeref(i)]),
        Ty::Stack(i) => tref("Stack", vec![ty_to_typeref(i)]),
        Ty::Dict(k, v) => tref("Dictionary", vec![ty_to_typeref(k), ty_to_typeref(v)]),
        Ty::Func(ps, r) => {
            let mut a: Vec<TypeRef> = ps.iter().map(ty_to_typeref).collect();
            if matches!(**r, Ty::Unit) {
                tref("Action", a)
            } else {
                a.push(ty_to_typeref(r));
                tref("Func", a)
            }
        }
        Ty::Class(n) | Ty::Enum(n) | Ty::Param(n) => tref(n, vec![]),
        Ty::Exception => tref("Exception", vec![]),
        other => tref(&other.to_string(), vec![]),
    }
}

pub(super) fn contains_param(t: &Ty) -> bool {
    match t {
        Ty::Param(_) => true,
        Ty::Nullable(i) | Ty::Array(i) | Ty::List(i) | Ty::Set(i) | Ty::Queue(i) | Ty::Stack(i) => contains_param(i),
        Ty::Dict(a, b) | Ty::Pair(a, b) => contains_param(a) || contains_param(b),
        Ty::Func(ps, r) => ps.iter().any(contains_param) || contains_param(r),
        _ => false,
    }
}

fn subst_ty(t: &Ty, b: &HashMap<String, Ty>) -> Ty {
    match t {
        Ty::Param(n) => b.get(&lower(n)).cloned().unwrap_or(Ty::Unknown),
        Ty::Nullable(i) => Ty::Nullable(Box::new(subst_ty(i, b))),
        Ty::Array(i) => Ty::Array(Box::new(subst_ty(i, b))),
        Ty::List(i) => Ty::List(Box::new(subst_ty(i, b))),
        Ty::Set(i) => Ty::Set(Box::new(subst_ty(i, b))),
        Ty::Queue(i) => Ty::Queue(Box::new(subst_ty(i, b))),
        Ty::Stack(i) => Ty::Stack(Box::new(subst_ty(i, b))),
        Ty::Dict(k, v) => Ty::Dict(Box::new(subst_ty(k, b)), Box::new(subst_ty(v, b))),
        Ty::Pair(k, v) => Ty::Pair(Box::new(subst_ty(k, b)), Box::new(subst_ty(v, b))),
        Ty::Func(ps, r) => Ty::Func(ps.iter().map(|p| subst_ty(p, b)).collect(), Box::new(subst_ty(r, b))),
        other => other.clone(),
    }
}

fn unify(p: &Ty, a: &Ty, b: &mut HashMap<String, Ty>) {
    match (p, a) {
        (Ty::Param(n), _) => {
            if matches!(a, Ty::Null | Ty::Unknown | Ty::Unit) {
                return;
            }
            let key = lower(n);
            match b.get(&key) {
                Some(prev) if prev == a => {}
                Some(prev) if prev.is_numeric() && a.is_numeric() => {
                    let r = promote(prev, a);
                    b.insert(key, r);
                }
                Some(_) => {}
                None => {
                    b.insert(key, a.clone());
                }
            }
        }
        (Ty::Nullable(pi), Ty::Nullable(ai)) => unify(pi, ai, b),
        (Ty::Nullable(pi), _) => unify(pi, a, b),
        (Ty::Array(pi), Ty::Array(ai)) | (Ty::List(pi), Ty::List(ai)) | (Ty::Set(pi), Ty::Set(ai)) | (Ty::Queue(pi), Ty::Queue(ai)) | (Ty::Stack(pi), Ty::Stack(ai)) => unify(pi, ai, b),
        (Ty::Dict(pk, pv), Ty::Dict(ak, av)) | (Ty::Pair(pk, pv), Ty::Pair(ak, av)) => {
            unify(pk, ak, b);
            unify(pv, av, b);
        }
        (Ty::Func(pp, pr), Ty::Func(ap, ar)) => {
            for (x, y) in pp.iter().zip(ap) {
                unify(x, y, b);
            }
            unify(pr, ar, b);
        }
        _ => {}
    }
}

impl Checker {
    pub(super) fn register_generics(&mut self, stmts: &[Stmt], module: Option<&str>) {
        for s in stmts {
            match &s.kind {
                StmtKind::Namespace(n) => self.register_generics(&n.members, module),
                StmtKind::Module(m) => self.register_generics(&m.members, Some(&lower(&m.name))),
                StmtKind::Class(c) if !c.type_params.is_empty() => {
                    let l = lower(&c.name);
                    if self.generic_classes.contains_key(&l) || self.classes.contains_key(&l) || self.modules.contains_key(&l) {
                        self.err("NVB2003", c.span, format!("'{}' is already declared", c.name));
                    } else {
                        self.generic_classes.insert(l, c.clone());
                    }
                }
                StmtKind::Func(f) if !f.type_params.is_empty() => {
                    let q = match module {
                        Some(m) => format!("{}.{}", m, lower(&f.name)),
                        None => lower(&f.name),
                    };
                    if self.generic_funcs.contains_key(&q) || self.funcs.contains_key(&q) {
                        self.err("NVB2003", f.span, format!("'{}' is already declared", f.name));
                    } else {
                        self.generic_funcs.insert(q, (f.clone(), module.map(|m| m.to_string())));
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn generic_key(&self, name: &str) -> Option<String> {
        let l = lower(name);
        if let Some(m) = &self.cur_module {
            let k = format!("{}.{}", m, l);
            if self.generic_funcs.contains_key(&k) {
                return Some(k);
            }
        }
        if self.generic_funcs.contains_key(&l) { Some(l) } else { None }
    }

    fn check_constraint(&mut self, tp: &TypeParam, arg: &Ty, map: &TMap, span: Span) {
        if let Some(c) = &tp.constraint {
            let c2 = subst_type(c, map);
            let ct = self.resolve_type(&c2);
            if !matches!(ct, Ty::Unknown) && !self.is_assignable(arg, &ct) {
                self.err("NVB2083", span, format!("type '{}' does not satisfy the constraint '{} As {}'", arg, tp.name, ct));
            }
        }
        if tp.new_constraint {
            if let Ty::Class(n) = arg {
                if let Some(info) = self.classes.get(&lower(n)) {
                    let needs_args = info.ctor.as_ref().map_or(false, |c| c.params.iter().any(|p| !p.optional));
                    if info.is_abstract || info.is_interface || needs_args {
                        self.err("NVB2083", span, format!("type '{}' does not satisfy the constraint '{} As New' (it needs an accessible parameterless constructor)", arg, tp.name));
                    }
                }
            }
        }
    }

    pub(super) fn instantiate_class(&mut self, lname: &str, args: Vec<Ty>, span: Span) -> Ty {
        let tpl = self.generic_classes[lname].clone();
        if args.len() != tpl.type_params.len() {
            self.err("NVB2002", span, format!("'{}' needs {} type argument(s), but {} were given", tpl.name, tpl.type_params.len(), args.len()));
            return Ty::Unknown;
        }
        if args.iter().any(contains_param) || args.iter().any(|a| matches!(a, Ty::Unknown)) {
            return Ty::Unknown;
        }
        let inst_name = format!("{}<{}>", tpl.name, args.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", "));
        let key = lower(&inst_name);
        if let Some(ci) = self.classes.get(&key) {
            return Ty::Class(ci.name.clone());
        }
        let map: TMap = tpl.type_params.iter().zip(args.iter()).map(|(p, a)| (lower(&p.name), ty_to_typeref(a))).collect();
        for (tp, a) in tpl.type_params.iter().zip(args.iter()) {
            self.check_constraint(tp, a, &map, span);
        }
        let mut decl = tpl;
        subst_class(&mut decl, &map);
        decl.name = inst_name.clone();
        decl.type_params.clear();
        self.classes.insert(
            key,
            ClassInfo {
                name: inst_name.clone(),
                lname: lower(&inst_name),
                is_interface: decl.is_interface,
                is_abstract: decl.is_abstract,
                base: None,
                interfaces: vec![],
                members: HashMap::new(),
                ctor: None,
            },
        );
        let mut st = vec![Stmt { kind: StmtKind::Class(decl), span }];
        self.resolve_class_headers(&mut st);
        self.collect_class_members(&mut st);
        let inst = st.pop().unwrap();
        self.pending.push((inst, None));
        Ty::Class(inst_name)
    }

    /// Call of a generic function: infer the type arguments, instantiate, then check as a normal call.
    pub(super) fn call_generic(&mut self, e: &mut Expr, key: &str, args: Vec<Arg>, span: Span) -> Ty {
        let (tpl, module) = self.generic_funcs[key].clone();
        let saved_diags = self.diags.len();
        let saved_tparams = std::mem::take(&mut self.tparams);
        self.tparams = tpl.type_params.iter().map(|p| lower(&p.name)).collect();
        let saved_module = self.cur_module.clone();
        self.cur_module = module.clone();
        let mut ptys: Vec<Ty> = Vec::new();
        for p in &tpl.params {
            let t = match &p.ty {
                Some(t) => {
                    let t = t.clone();
                    self.resolve_type(&t)
                }
                None => Ty::Unknown,
            };
            ptys.push(if p.param_array || p.array_suffix { Ty::Array(Box::new(t)) } else { t });
        }
        self.tparams = saved_tparams;
        self.cur_module = saved_module;
        // inference: plain arguments first, lambdas second
        let mut bind: HashMap<String, Ty> = HashMap::new();
        let mut probes: Vec<(usize, Expr)> = Vec::new();
        let mut pos = 0usize;
        for a in args.iter() {
            let idx = match &a.name {
                Some(n) => tpl.params.iter().position(|p| p.name.eq_ignore_ascii_case(n)),
                None => {
                    let i = pos;
                    pos += 1;
                    Some(i.min(ptys.len().saturating_sub(1)))
                }
            };
            if let Some(i) = idx {
                probes.push((i, a.value.clone()));
            }
        }
        for (i, v) in probes.iter_mut() {
            if matches!(v.kind, ExprKind::Lambda(_)) || *i >= ptys.len() {
                continue;
            }
            self.check_expr(v, None);
            let is_pa = tpl.params[*i].param_array;
            let target = if is_pa && v.ty != ptys[*i] {
                match &ptys[*i] {
                    Ty::Array(inner) => (**inner).clone(),
                    o => o.clone(),
                }
            } else {
                ptys[*i].clone()
            };
            unify(&target, &v.ty.clone(), &mut bind);
        }
        for (i, v) in probes.iter_mut() {
            if !matches!(v.kind, ExprKind::Lambda(_)) || *i >= ptys.len() {
                continue;
            }
            let expected = subst_ty(&ptys[*i], &bind);
            self.check_expr(v, Some(&expected));
            unify(&ptys[*i], &v.ty.clone(), &mut bind);
        }
        self.diags.truncate(saved_diags);
        let mut targs = Vec::new();
        for tp in &tpl.type_params {
            match bind.get(&lower(&tp.name)) {
                Some(t) if !contains_param(t) => targs.push(t.clone()),
                _ => {
                    self.err_hint("NVB2012", span, format!("cannot infer the type parameter '{}' of '{}'", tp.name, tpl.name), "pass arguments whose types determine it (explicit type arguments are not supported yet)");
                    for mut a in args {
                        self.check_expr(&mut a.value, None);
                    }
                    e.ty = Ty::Unknown;
                    return Ty::Unknown;
                }
            }
        }
        let inst_name = format!("{}<{}>", tpl.name, targs.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", "));
        let qname = lower(&inst_name);
        if !self.funcs.contains_key(&qname) {
            let map: TMap = tpl.type_params.iter().zip(targs.iter()).map(|(p, a)| (lower(&p.name), ty_to_typeref(a))).collect();
            for (tp, a) in tpl.type_params.iter().zip(targs.iter()) {
                self.check_constraint(tp, a, &map, span);
            }
            let mut decl = tpl.clone();
            subst_func(&mut decl, &map);
            decl.name = inst_name.clone();
            decl.type_params.clear();
            let saved_module = self.cur_module.clone();
            self.cur_module = module.clone();
            let sig = self.make_sig(&mut decl, qname.clone(), inst_name.clone(), module.as_deref());
            self.cur_module = saved_module;
            self.funcs.insert(qname.clone(), sig);
            self.pending.push((Stmt { kind: StmtKind::Func(decl), span }, module));
        }
        let sig = self.funcs[&qname].clone();
        self.finish_user_call(e, &sig, args, span)
    }
}
