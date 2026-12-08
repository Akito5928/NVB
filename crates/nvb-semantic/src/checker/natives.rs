//! Typing of runtime-library objects (JSON, HTTP, databases, DateTime, ...).
use super::*;

pub(super) fn native_type_name(t: &Ty) -> Option<String> {
    match t {
        Ty::Native(n) => Some(n.clone()),
        Ty::DateTime => Some("DateTime".to_string()),
        Ty::TimeSpan => Some("TimeSpan".to_string()),
        _ => None,
    }
}

impl Checker {
    /// Check call arguments against a builtin/native signature.
    /// Returns the checked arguments and the result type.
    pub(super) fn check_builtin_args(&mut self, sig: &BSig, args: Vec<Arg>, span: Span) -> (Vec<Expr>, Ty) {
        let max = if sig.variadic { usize::MAX } else { sig.params.len() };
        let min = sig.params.iter().filter(|p| !p.optional).count();
        let mut out: Vec<Expr> = Vec::new();
        let mut ok = true;
        if args.len() > max || args.len() < min {
            let expect = if sig.variadic {
                format!("at least {}", min)
            } else if min == max {
                format!("{}", max)
            } else {
                format!("{} to {}", min, max)
            };
            self.err("NVB2050", span, format!("'{}' takes {} argument(s), but {} were given", sig.name, expect, args.len()));
            ok = false;
        }
        let mut num_ty: Option<Ty> = None;
        for (i, a) in args.into_iter().enumerate() {
            let mut v = a.value;
            if a.name.is_some() {
                self.err("NVB2052", v.span, "named arguments are only supported for user-defined functions");
            }
            let p = sig.params.get(i).or(if sig.variadic { sig.params.last() } else { None });
            let hint = p.and_then(|p| p.alts.first().cloned());
            self.check_expr(&mut v, hint.as_ref());
            match p {
                Some(p) if p.num => {
                    if !v.ty.is_numeric() && !matches!(v.ty, Ty::Unknown) {
                        self.err("NVB2020", v.span, format!("'{}' needs a numeric argument, found '{}'", sig.name, v.ty));
                        ok = false;
                    } else {
                        num_ty = Some(match &num_ty {
                            Some(t) => promote(t, &v.ty),
                            None => promote(&v.ty, &v.ty),
                        });
                    }
                }
                Some(p) => {
                    if let Some(alt) = p.alts.iter().find(|t| self.is_assignable(&v.ty, t)).cloned() {
                        if !matches!(alt, Ty::Object) {
                            self.coerce(&mut v, &alt);
                        } else if matches!(v.ty, Ty::Unit) {
                            self.err("NVB2032", v.span, "this expression does not return a value");
                        }
                    } else if !matches!(v.ty, Ty::Unknown) {
                        let first = p.alts[0].clone();
                        self.coerce(&mut v, &first);
                        ok = false;
                    }
                }
                None => {}
            }
            out.push(v);
        }
        let ret = if sig.ret_num { num_ty.unwrap_or(Ty::Integer) } else { sig.ret.clone() };
        let ret = if ok { ret } else if sig.ret_num { Ty::Unknown } else { sig.ret.clone() };
        (out, ret)
    }

    /// `obj.Member` / `obj.Method(args)` where obj is a runtime-library object or a date/time value.
    pub(super) fn native_member(&mut self, e: &mut Expr, obj: Box<Expr>, tn: &str, name: &str, nullc: bool, lift: bool, args: Option<Vec<Arg>>, span: Span) -> Ty {
        let lname = lower(name);
        let wrap = |t: Ty| if lift { Ty::Nullable(Box::new(t)) } else { t };
        if let Some(sig) = native_method_sig(tn, name) {
            if args.is_none() && sig.params.iter().any(|p| !p.optional) {
                self.err("NVB2050", span, format!("method '{}' needs arguments: use '{}(...)'", name, name));
                e.ty = Ty::Unknown;
                return Ty::Unknown;
            }
            let (out, ret) = self.check_builtin_args(&sig, args.unwrap_or_default(), span);
            let ty = wrap(ret);
            e.kind = ExprKind::MethodCall(obj, lname, out, nullc);
            e.ty = ty.clone();
            return ty;
        }
        if let Some(pt) = native_prop_ty(tn, name) {
            let prop = Expr { kind: ExprKind::Prop(obj, lname, nullc), span, ty: wrap(pt) };
            return match args {
                None => {
                    e.kind = prop.kind;
                    e.ty = prop.ty.clone();
                    prop.ty
                }
                Some(a) => self.finish_index(e, prop, a, span),
            };
        }
        if lname == "tostring" && args.as_ref().map_or(true, |a| a.is_empty()) {
            e.kind = ExprKind::MethodCall(obj, lname, vec![], nullc);
            e.ty = wrap(Ty::String);
            return e.ty.clone();
        }
        self.err("NVB2001", span, format!("type '{}' has no member '{}'", tn, name));
        if let Some(a) = args {
            for mut x in a {
                self.check_expr(&mut x.value, None);
            }
        }
        e.ty = Ty::Unknown;
        Ty::Unknown
    }

    /// Result type of an operator on date/time values, if it is one.
    pub(super) fn temporal_op(&self, op: BinOp, lt: &Ty, rt: &Ty) -> Option<Ty> {
        use Ty::*;
        match (op, lt, rt) {
            (BinOp::Add, DateTime, TimeSpan) | (BinOp::Add, TimeSpan, DateTime) | (BinOp::Sub, DateTime, TimeSpan) => Some(DateTime),
            (BinOp::Sub, DateTime, DateTime) => Some(TimeSpan),
            (BinOp::Add, TimeSpan, TimeSpan) | (BinOp::Sub, TimeSpan, TimeSpan) => Some(TimeSpan),
            (BinOp::Mul, TimeSpan, n) | (BinOp::Mul, n, TimeSpan) if n.is_numeric() => Some(TimeSpan),
            (BinOp::Div, TimeSpan, n) if n.is_numeric() => Some(TimeSpan),
            _ => None,
        }
    }
}
