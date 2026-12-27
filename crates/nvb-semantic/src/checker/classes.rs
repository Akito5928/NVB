//! Classes, interfaces, inheritance and members.
use super::*;

#[derive(Clone)]
pub(super) struct MemberSig {
    pub name: String,
    pub lname: String,
    /// field/property type, or the return type of a method
    pub ty: Ty,
    pub params: Vec<ParamSig>,
    pub is_method: bool,
    pub access: Access,
    pub shared: bool,
    pub modifier: MethodMod,
    /// lowercase name of the declaring class
    pub owner: String,
    pub qname: String,
    #[allow(dead_code)]
    pub is_const: bool,
}

#[derive(Clone)]
pub(super) struct ClassInfo {
    pub name: String,
    pub lname: String,
    pub is_interface: bool,
    pub is_abstract: bool,
    pub base: Option<String>,
    pub interfaces: Vec<String>,
    pub members: HashMap<String, MemberSig>,
    pub ctor: Option<MemberSig>,
}

fn class_decls<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a ClassDecl>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Class(c) => out.push(c),
            StmtKind::Namespace(n) => class_decls(&n.members, out),
            _ => {}
        }
    }
}

fn class_decls_mut<'a>(stmts: &'a mut [Stmt], out: &mut Vec<&'a mut ClassDecl>) {
    for s in stmts {
        match &mut s.kind {
            StmtKind::Class(c) => out.push(c),
            StmtKind::Namespace(n) => class_decls_mut(&mut n.members, out),
            _ => {}
        }
    }
}

impl Checker {
    // ------------------------------------------------------------ registration passes
    pub(super) fn register_classes(&mut self, stmts: &[Stmt]) {
        let mut decls = Vec::new();
        class_decls(stmts, &mut decls);
        for c in decls {
            if !c.type_params.is_empty() {
                continue;
            }
            let l = lower(&c.name);
            if self.classes.contains_key(&l) || self.modules.contains_key(&l) {
                self.err("NVB2003", c.span, format!("'{}' is already declared", c.name));
                continue;
            }
            self.classes.insert(
                l.clone(),
                ClassInfo {
                    name: c.name.clone(),
                    lname: l,
                    is_interface: c.is_interface,
                    is_abstract: c.is_abstract,
                    base: None,
                    interfaces: vec![],
                    members: HashMap::new(),
                    ctor: None,
                },
            );
        }
    }

    pub(super) fn resolve_class_headers(&mut self, stmts: &mut [Stmt]) {
        let mut decls = Vec::new();
        class_decls_mut(stmts, &mut decls);
        for c in decls.iter() {
            let l = lower(&c.name);
            if !self.classes.contains_key(&l) {
                continue;
            }
            let mut base = None;
            if let Some(tr) = &c.base {
                let tr = tr.clone();
                match self.resolve_type(&tr) {
                    Ty::Class(n) => {
                        let b = self.classes[&lower(&n)].clone();
                        if b.is_interface {
                            self.err_hint("NVB2078", tr.span, format!("'{}' is an interface and cannot be inherited by a class", tr.name), "use 'Implements' instead of 'Inherits'");
                        } else {
                            base = Some(b.lname.clone());
                        }
                    }
                    Ty::Unknown => {}
                    _ => self.err("NVB2078", tr.span, format!("'{}' cannot be used as a base class", tr.name)),
                }
            }
            let mut ifaces = Vec::new();
            for tr in &c.implements {
                let tr = tr.clone();
                match self.resolve_type(&tr) {
                    Ty::Class(n) => {
                        let i = self.classes[&lower(&n)].clone();
                        if !i.is_interface {
                            self.err("NVB2078", tr.span, format!("'{}' is not an interface", tr.name));
                        } else {
                            ifaces.push(i.lname.clone());
                        }
                    }
                    Ty::Unknown => {}
                    _ => self.err("NVB2078", tr.span, format!("'{}' is not an interface", tr.name)),
                }
            }
            let info = self.classes.get_mut(&l).unwrap();
            info.base = base;
            info.interfaces = ifaces;
        }
        // cycle detection
        for c in decls.iter() {
            let l = lower(&c.name);
            if !self.classes.contains_key(&l) {
                continue;
            }
            if self.ancestors(&l).contains(&l) {
                self.err("NVB2079", c.span, format!("'{}' inherits from itself (cyclic inheritance)", c.name));
                let info = self.classes.get_mut(&l).unwrap();
                info.base = None;
                info.interfaces.clear();
            }
        }
    }

    pub(super) fn ancestors(&self, lname: &str) -> HashSet<String> {
        let mut seen = HashSet::new();
        let mut stack = vec![lname.to_string()];
        let mut first = true;
        while let Some(c) = stack.pop() {
            if !first && !seen.insert(c.clone()) {
                continue;
            }
            first = false;
            if let Some(info) = self.classes.get(&c) {
                if let Some(b) = &info.base {
                    if !seen.contains(b) {
                        stack.push(b.clone());
                    }
                }
                for i in &info.interfaces {
                    if !seen.contains(i) {
                        stack.push(i.clone());
                    }
                }
            }
        }
        seen
    }

    pub(super) fn class_conforms(&self, a: &str, b: &str) -> bool {
        let (la, lb) = (lower(a), lower(b));
        la == lb || self.ancestors(&la).contains(&lb)
    }

    pub(super) fn is_assignable(&self, from: &Ty, to: &Ty) -> bool {
        match (from, to) {
            (Ty::Class(a), Ty::Class(b)) => a == b || self.class_conforms(a, b),
            (Ty::Native(a), Ty::Native(b)) if b == "Widget" => is_widget(a),
            (Ty::Nullable(a), Ty::Nullable(b)) => self.is_assignable(a, b),
            (f, Ty::Nullable(b)) if !matches!(f, Ty::Null | Ty::Nullable(_)) => self.is_assignable(f, b),
            _ => assignable(from, to),
        }
    }

    pub(super) fn find_member_ex(&self, class: &str, name: &str, ifaces: bool) -> Option<MemberSig> {
        let mut seen = HashSet::new();
        let mut cur = Some(class.to_string());
        while let Some(c) = cur {
            if !seen.insert(c.clone()) {
                break;
            }
            let info = self.classes.get(&c)?;
            if let Some(m) = info.members.get(name) {
                return Some(m.clone());
            }
            if ifaces {
                for i in &info.interfaces {
                    if let Some(m) = self.find_member_ex(i, name, true) {
                        return Some(m);
                    }
                }
            }
            cur = info.base.clone();
        }
        None
    }

    pub(super) fn find_member(&self, class: &str, name: &str) -> Option<MemberSig> {
        self.find_member_ex(class, name, true)
    }

    fn fsig(&self, m: &MemberSig) -> FuncSig {
        let owner = self.classes.get(&m.owner).map(|c| c.name.clone()).unwrap_or_default();
        FuncSig { qname: m.qname.clone(), display: format!("{}.{}", owner, m.name), params: m.params.clone(), ret: m.ty.clone(), private: false, module: None }
    }

    pub(super) fn check_access(&mut self, m: &MemberSig, span: Span) {
        let ok = match m.access {
            Access::Public | Access::Friend => true,
            Access::Private => self.cur_class.as_deref() == Some(m.owner.as_str()),
            Access::Protected => self.cur_class.as_ref().map_or(false, |c| self.class_conforms(c, &m.owner)),
        };
        if !ok {
            let owner = self.classes.get(&m.owner).map(|c| c.name.clone()).unwrap_or_default();
            self.err("NVB2070", span, format!("'{}.{}' is {:?} and cannot be accessed from here", owner, m.name, m.access));
        }
    }

    pub(super) fn collect_class_members(&mut self, stmts: &mut [Stmt]) {
        let mut decls = Vec::new();
        class_decls_mut(stmts, &mut decls);
        for c in decls {
            let lc = lower(&c.name);
            let Some(mut info) = self.classes.get(&lc).cloned() else { continue };
            let is_iface = c.is_interface;
            for m in c.members.iter_mut() {
                let (access, shared_kw, modifier) = (m.access, m.shared, m.modifier);
                match &mut m.kind {
                    MemberKind::Field(f) | MemberKind::Property(f) => {
                        let is_prop = false;
                        let _ = is_prop;
                        if is_iface && !matches!(m.access, Access::Public) {
                            self.err("NVB2080", f.name_span, "interface members are always Public");
                        }
                        let ty = match &f.ty {
                            Some(t) => {
                                let t = t.clone();
                                self.resolve_type(&t)
                            }
                            None => {
                                self.err_hint("NVB2010", f.name_span, format!("'{}' needs a type", f.name), format!("write '{} As <Type>'", f.name));
                                Ty::Unknown
                            }
                        };
                        f.resolved = ty.clone();
                        let shared = shared_kw || f.is_const;
                        let l = lower(&f.name);
                        if info.members.contains_key(&l) {
                            self.err("NVB2003", f.name_span, format!("'{}' is already declared in '{}'", f.name, c.name));
                            continue;
                        }
                        let qname = if shared { format!("{}::{}", lc, l) } else { String::new() };
                        if shared {
                            self.globals.insert(qname.clone(), GlobalInfo { ty: ty.clone(), is_const: f.is_const });
                        }
                        info.members.insert(
                            l.clone(),
                            MemberSig { name: f.name.clone(), lname: l, ty, params: vec![], is_method: false, access, shared, modifier, owner: lc.clone(), qname, is_const: f.is_const },
                        );
                    }
                    MemberKind::Method(f) => {
                        if f.is_async {
                            self.err_hint("NVB2090", f.span, format!("Async method '{}' is not implemented yet", f.name), "declare the Async Function at module level");
                            continue;
                        }
                        if !f.type_params.is_empty() {
                            self.err_hint("NVB2090", f.span, format!("generic method '{}' is not implemented yet", f.name), "declare a generic Function at module level instead, or make the class generic");
                            continue;
                        }
                        let is_ctor = f.name.eq_ignore_ascii_case("new");
                        let l = lower(&f.name);
                        if is_ctor && is_iface {
                            self.err("NVB2080", f.span, "an interface cannot declare a constructor");
                            continue;
                        }
                        if is_ctor && shared_kw {
                            self.err("NVB2080", f.span, "a constructor cannot be Shared");
                            continue;
                        }
                        let qname = format!("{}::{}", lc, l);
                        let display = format!("{}.{}", c.name, f.name);
                        let sig = self.make_sig(f, qname.clone(), display, None);
                        let ms = MemberSig {
                            name: f.name.clone(),
                            lname: l.clone(),
                            ty: sig.ret.clone(),
                            params: sig.params.clone(),
                            is_method: true,
                            access,
                            shared: shared_kw,
                            modifier,
                            owner: lc.clone(),
                            qname: qname.clone(),
                            is_const: false,
                        };
                        if is_ctor {
                            if info.ctor.is_some() {
                                self.err("NVB2003", f.span, format!("'{}' already has a constructor (overloads are not implemented yet)", c.name));
                            }
                            info.ctor = Some(ms);
                        } else {
                            if info.members.contains_key(&l) {
                                self.err("NVB2003", f.span, format!("'{}' is already declared in '{}' (overloads are not implemented yet)", f.name, c.name));
                                continue;
                            }
                            info.members.insert(l, ms);
                        }
                        self.funcs.insert(qname, sig);
                    }
                }
            }
            self.classes.insert(lc, info);
        }
    }

    pub(super) fn validate_classes(&mut self, stmts: &[Stmt]) {
        let mut decls = Vec::new();
        class_decls(stmts, &mut decls);
        for c in decls {
            let lc = lower(&c.name);
            let Some(info) = self.classes.get(&lc).cloned() else { continue };
            if c.is_interface {
                continue;
            }
            for m in &c.members {
                let MemberKind::Method(f) = &m.kind else { continue };
                if f.name.eq_ignore_ascii_case("new") {
                    continue;
                }
                let l = lower(&f.name);
                let base_m = info.base.as_ref().and_then(|b| self.find_member_ex(b, &l, false));
                if m.shared && m.modifier != MethodMod::Normal {
                    self.err("NVB2072", f.span, "a Shared method cannot be Overridable, Overrides or MustOverride");
                }
                match m.modifier {
                    MethodMod::Overrides => match &base_m {
                        Some(bm) if bm.is_method && matches!(bm.modifier, MethodMod::Overridable | MethodMod::Overrides | MethodMod::MustOverride) => {
                            let me = &info.members[&l];
                            let same = me.params.len() == bm.params.len() && me.params.iter().zip(&bm.params).all(|(a, b)| a.ty == b.ty) && me.ty == bm.ty;
                            if !same {
                                self.err("NVB2071", f.span, format!("'{}' does not match the signature of the method it overrides", f.name));
                            }
                        }
                        None if l == "tostring" && f.params.is_empty() => {}
                        _ => self.err_hint("NVB2071", f.span, format!("'{}' marked Overrides, but there is no Overridable method to override", f.name), "mark the base method 'Overridable'"),
                    },
                    MethodMod::MustOverride => {
                        if !c.is_abstract {
                            self.err_hint("NVB2073", f.span, "MustOverride is only allowed in a MustInherit class", "declare the class 'MustInherit'");
                        }
                    }
                    _ => {
                        if let Some(bm) = &base_m {
                            if bm.is_method {
                                self.err_hint("NVB2072", f.span, format!("'{}' hides a method of the base class", f.name), "mark the base method 'Overridable' and this one 'Overrides'");
                            }
                        }
                    }
                }
            }
            for (l, mem) in &info.members {
                if !mem.is_method {
                    if let Some(bm) = info.base.as_ref().and_then(|b| self.find_member_ex(b, l, false)) {
                        let _ = bm;
                        self.err("NVB2072", c.span, format!("'{}' hides a member of the base class", mem.name));
                    }
                }
            }
            if c.is_abstract {
                continue;
            }
            // all MustOverride members implemented?
            let mut chain = Vec::new();
            let mut cur = info.base.clone();
            while let Some(b) = cur {
                if chain.contains(&b) {
                    break;
                }
                chain.push(b.clone());
                cur = self.classes.get(&b).and_then(|i| i.base.clone());
            }
            for b in &chain {
                let names: Vec<String> = self.classes[b].members.iter().filter(|(_, m)| m.modifier == MethodMod::MustOverride).map(|(n, _)| n.clone()).collect();
                for n in names {
                    if let Some(res) = self.find_member_ex(&lc, &n, false) {
                        if res.modifier == MethodMod::MustOverride {
                            self.err("NVB2073", c.span, format!("'{}' must override the abstract member '{}'", c.name, res.name));
                        }
                    }
                }
            }
            // interfaces
            let mut ifaces: Vec<String> = self.ancestors(&lc).into_iter().filter(|a| self.classes.get(a).map_or(false, |i| i.is_interface)).collect();
            ifaces.sort();
            for i in ifaces {
                let iinfo = self.classes[&i].clone();
                let mut names: Vec<&MemberSig> = iinfo.members.values().collect();
                names.sort_by(|a, b| a.lname.cmp(&b.lname));
                for im in names {
                    match self.find_member_ex(&lc, &im.lname, false) {
                        Some(cm) if cm.is_method == im.is_method && !cm.shared && matches!(cm.access, Access::Public | Access::Friend) => {
                            let ok = if im.is_method {
                                cm.params.len() == im.params.len() && cm.params.iter().zip(&im.params).all(|(a, b)| a.ty == b.ty) && cm.ty == im.ty
                            } else {
                                cm.ty == im.ty
                            };
                            if !ok {
                                self.err("NVB2074", c.span, format!("'{}.{}' does not match the signature declared by interface '{}'", c.name, im.name, iinfo.name));
                            }
                        }
                        _ => self.err("NVB2074", c.span, format!("'{}' does not implement '{}.{}' (it must be a Public instance member)", c.name, iinfo.name, im.name)),
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ bodies
    pub(super) fn check_class_bodies(&mut self, c: &mut ClassDecl) {
        let lc = lower(&c.name);
        if c.is_interface || !self.classes.contains_key(&lc) {
            return;
        }
        let orig = c.name.clone();
        for m in c.members.iter_mut() {
            let shared = m.shared;
            let modifier = m.modifier;
            match &mut m.kind {
                MemberKind::Method(f) => {
                    if modifier == MethodMod::MustOverride {
                        continue;
                    }
                    self.check_method(f, &lc, &orig, shared);
                }
                MemberKind::Field(f) | MemberKind::Property(f) => {
                    let shared = shared || f.is_const;
                    if let Some(init) = &mut f.init {
                        self.cur_class = Some(lc.clone());
                        self.in_shared = shared;
                        self.push();
                        if !shared {
                            self.declare_local("Me", f.name_span, Ty::Class(orig.clone()), true);
                        }
                        let ty = f.resolved.clone();
                        self.check_expr(init, Some(&ty));
                        self.coerce(init, &ty);
                        if f.is_const && !is_const_expr(init, self) {
                            self.err("NVB2023", init.span, "a Const must be initialized with a constant expression");
                        }
                        self.pop();
                        self.cur_class = None;
                        self.in_shared = false;
                    }
                }
            }
        }
    }

    fn check_method(&mut self, f: &mut FuncDecl, lc: &str, orig: &str, shared: bool) {
        self.cur_class = Some(lc.to_string());
        self.in_shared = shared;
        self.cur_module = None;
        self.func = Some(FuncCtx { ret: f.ret_ty.clone(), is_async: f.is_async, is_sub: f.is_sub, infer: false, rets: Vec::new() });
        self.loops.clear();
        self.push();
        if !shared {
            self.declare_local("Me", f.span, Ty::Class(orig.to_string()), true);
        }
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
        self.cur_class = None;
        self.in_shared = false;
    }

    // ------------------------------------------------------------ expressions
    fn me_expr(&self, span: Span) -> Expr {
        let ty = self.cur_class.as_ref().and_then(|c| self.classes.get(c)).map(|i| Ty::Class(i.name.clone())).unwrap_or(Ty::Unknown);
        Expr { kind: ExprKind::Ident("Me".to_string()), span, ty }
    }

    /// An identifier that names a member of the current class.
    pub(super) fn implicit_member(&mut self, e: &mut Expr, name: &str) -> Option<Ty> {
        let cls = self.cur_class.clone()?;
        let m = self.find_member(&cls, &lower(name))?;
        if m.is_method {
            return None;
        }
        self.check_access(&m, e.span);
        if m.shared {
            e.kind = ExprKind::Global(m.qname.clone());
        } else {
            if self.in_shared {
                self.err("NVB2076", e.span, format!("'{}' is an instance member and cannot be used in a Shared method", m.name));
            }
            let me = self.me_expr(e.span);
            e.kind = ExprKind::Prop(Box::new(me), m.lname.clone(), false);
        }
        e.ty = m.ty.clone();
        Some(m.ty)
    }

    /// `Foo(args)` where Foo is a method of the current class.
    pub(super) fn implicit_method_call(&mut self, e: &mut Expr, name: &str, args: Vec<Arg>, span: Span) -> Result<Ty, Vec<Arg>> {
        let Some(cls) = self.cur_class.clone() else { return Err(args) };
        let Some(m) = self.find_member(&cls, &lower(name)) else { return Err(args) };
        if !m.is_method {
            return Err(args);
        }
        self.check_access(&m, span);
        let sig = self.fsig(&m);
        let Some(a) = self.build_user_call(&sig, args, span) else {
            e.ty = Ty::Unknown;
            return Ok(Ty::Unknown);
        };
        if m.shared {
            e.kind = ExprKind::FuncCall(m.qname.clone(), a);
        } else {
            if self.in_shared {
                self.err("NVB2076", span, format!("'{}' is an instance method and cannot be called from a Shared method", m.name));
            }
            let me = self.me_expr(span);
            e.kind = ExprKind::MethodCall(Box::new(me), m.lname.clone(), a, false);
        }
        e.ty = m.ty.clone();
        Ok(m.ty)
    }

    /// `MyBase.New(...)` and `MyBase.Method(...)`.
    pub(super) fn call_mybase(&mut self, e: &mut Expr, name: &str, args: Vec<Arg>, span: Span) -> Ty {
        let base = self.cur_class.as_ref().and_then(|c| self.classes.get(c)).and_then(|i| i.base.clone());
        let Some(base) = base else {
            self.err("NVB2081", span, "'MyBase' is only available in a class that inherits from another class");
            for mut a in args {
                self.check_expr(&mut a.value, None);
            }
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        };
        if self.in_shared {
            self.err("NVB2076", span, "'MyBase' cannot be used in a Shared method");
        }
        let me = self.me_expr(span);
        if name.eq_ignore_ascii_case("new") {
            let binfo = self.classes[&base].clone();
            let sig = match &binfo.ctor {
                Some(c) => self.fsig(c),
                None => FuncSig { qname: format!("{}::new", base), display: format!("{}.New", binfo.name), params: vec![], ret: Ty::Unit, private: false, module: None },
            };
            if let Some(c) = &binfo.ctor {
                self.check_access(&c.clone(), span);
            }
            let Some(mut a) = self.build_user_call(&sig, args, span) else {
                e.ty = Ty::Unknown;
                return Ty::Unknown;
            };
            a.insert(0, me);
            e.kind = ExprKind::FuncCall(sig.qname, a);
            e.ty = Ty::Unit;
            return Ty::Unit;
        }
        let Some(m) = self.find_member_ex(&base, &lower(name), false).filter(|m| m.is_method) else {
            self.err("NVB2001", span, format!("the base class has no method '{}'", name));
            for mut a in args {
                self.check_expr(&mut a.value, None);
            }
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        };
        if m.modifier == MethodMod::MustOverride {
            self.err("NVB2082", span, format!("'{}' is abstract and cannot be called through MyBase", m.name));
        }
        self.check_access(&m, span);
        let sig = self.fsig(&m);
        let Some(mut a) = self.build_user_call(&sig, args, span) else {
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        };
        a.insert(0, me);
        e.kind = ExprKind::FuncCall(m.qname.clone(), a);
        e.ty = m.ty.clone();
        m.ty
    }

    /// `ClassName.Member` / `ClassName.Method(args)`: Shared members.
    pub(super) fn static_user_member(&mut self, e: &mut Expr, lc: &str, name: &str, args: Option<Vec<Arg>>, span: Span) -> Ty {
        let cname = self.classes[lc].name.clone();
        let Some(m) = self.find_member(lc, &lower(name)) else {
            self.err("NVB2001", span, format!("'{}' has no member '{}'", cname, name));
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        };
        if !m.shared {
            self.err_hint("NVB2077", span, format!("'{}.{}' is an instance member", cname, m.name), "create an object first, or declare the member 'Shared'");
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        }
        self.check_access(&m, span);
        if !m.is_method {
            e.kind = ExprKind::Global(m.qname.clone());
            e.ty = m.ty.clone();
            return m.ty;
        }
        let sig = self.fsig(&m);
        match self.build_user_call(&sig, args.unwrap_or_default(), span) {
            Some(a) => {
                e.kind = ExprKind::FuncCall(m.qname.clone(), a);
                e.ty = m.ty.clone();
                m.ty
            }
            None => {
                e.ty = Ty::Unknown;
                Ty::Unknown
            }
        }
    }

    /// `obj.Member` / `obj.Method(args)` where obj is a class or interface type.
    pub(super) fn instance_member(&mut self, e: &mut Expr, obj: Box<Expr>, cname: &str, name: &str, nullc: bool, lift: bool, args: Option<Vec<Arg>>, span: Span) -> Ty {
        let lc = lower(cname);
        let lname = lower(name);
        let wrap = |t: Ty| if lift { Ty::Nullable(Box::new(t)) } else { t };
        let Some(m) = self.find_member(&lc, &lname) else {
            if lname == "tostring" && args.as_ref().map_or(true, |a| a.is_empty()) {
                e.kind = ExprKind::MethodCall(obj, lname, vec![], nullc);
                e.ty = wrap(Ty::String);
                return e.ty.clone();
            }
            self.err("NVB2001", span, format!("type '{}' has no member '{}'", cname, name));
            if let Some(a) = args {
                for mut x in a {
                    self.check_expr(&mut x.value, None);
                }
            }
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        };
        if m.shared {
            self.err_hint("NVB2077", span, format!("'{}' is Shared", m.name), format!("access it through the class name: {}.{}", self.classes[&m.owner].name, m.name));
        }
        self.check_access(&m, span);
        if !m.is_method {
            let prop = Expr { kind: ExprKind::Prop(obj, m.lname.clone(), nullc), span, ty: wrap(m.ty.clone()) };
            return match args {
                None => {
                    e.kind = prop.kind;
                    e.ty = prop.ty.clone();
                    prop.ty
                }
                Some(a) => self.finish_index(e, prop, a, span),
            };
        }
        let sig = self.fsig(&m);
        match self.build_user_call(&sig, args.unwrap_or_default(), span) {
            Some(a) => {
                let ty = wrap(m.ty.clone());
                e.kind = ExprKind::MethodCall(obj, m.lname.clone(), a, nullc);
                e.ty = ty.clone();
                ty
            }
            None => {
                e.ty = Ty::Unknown;
                Ty::Unknown
            }
        }
    }

    pub(super) fn new_class(&mut self, e: &mut Expr, ty: Ty, args: Vec<Arg>, span: Span) -> Ty {
        let Ty::Class(name) = &ty else { unreachable!() };
        let lc = lower(name);
        let info = self.classes[&lc].clone();
        if info.is_interface || info.is_abstract {
            self.err("NVB2075", span, format!("cannot create an instance of {} '{}'", if info.is_interface { "interface" } else { "abstract class" }, info.name));
            e.ty = Ty::Unknown;
            return Ty::Unknown;
        }
        let sig = match &info.ctor {
            Some(c) => {
                self.check_access(&c.clone(), span);
                self.fsig(c)
            }
            None => FuncSig { qname: format!("{}::new", lc), display: format!("{}.New", info.name), params: vec![], ret: Ty::Unit, private: false, module: None },
        };
        match self.build_user_call(&sig, args, span) {
            Some(a) => {
                e.kind = ExprKind::NewObj(format!("class:{}", lc), a);
                e.ty = ty.clone();
                ty
            }
            None => {
                e.ty = Ty::Unknown;
                Ty::Unknown
            }
        }
    }
}
