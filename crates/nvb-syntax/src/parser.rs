use crate::ast::*;
use crate::diag::*;
use crate::lexer::*;

type PR<T> = Result<T, ()>;

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    pub diags: Vec<Diagnostic>,
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("'{}'", s),
        Tok::Kw(k) => format!("keyword '{}'", k),
        Tok::Int(v) => format!("number {}", v),
        Tok::Float(v) => format!("number {}", v),
        Tok::Str(_) | Tok::Interp(_) => "a string".to_string(),
        Tok::Char(_) => "a character literal".to_string(),
        Tok::Op(o) => format!("'{}'", o),
        Tok::Newline => "end of line".to_string(),
        Tok::Eof => "end of file".to_string(),
    }
}

impl Parser {
    pub fn new(toks: Vec<Token>) -> Self {
        Parser { toks, pos: 0, diags: Vec::new() }
    }

    // ---------- token helpers ----------
    fn peek(&self) -> &Tok {
        &self.toks[self.pos.min(self.toks.len() - 1)].tok
    }
    fn peek_at(&self, n: usize) -> &Tok {
        &self.toks[(self.pos + n).min(self.toks.len() - 1)].tok
    }
    fn span(&self) -> Span {
        self.toks[self.pos.min(self.toks.len() - 1)].span
    }
    fn raw(&self) -> String {
        self.toks[self.pos.min(self.toks.len() - 1)].raw.clone()
    }
    fn advance(&mut self) -> Token {
        let t = self.toks[self.pos.min(self.toks.len() - 1)].clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }
    fn at_kw(&self, k: &str) -> bool {
        matches!(self.peek(), Tok::Kw(x) if *x == k)
    }
    fn eat_kw(&mut self, k: &str) -> bool {
        if self.at_kw(k) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn at_op(&self, o: &str) -> bool {
        matches!(self.peek(), Tok::Op(x) if *x == o)
    }
    fn eat_op(&mut self, o: &str) -> bool {
        if self.at_op(o) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn at_eol(&self) -> bool {
        matches!(self.peek(), Tok::Newline | Tok::Eof)
    }
    fn err<T>(&mut self, code: &'static str, msg: impl Into<String>) -> PR<T> {
        let span = self.span();
        self.diags.push(Diagnostic::error(code, span, msg));
        Err(())
    }
    fn err_hint<T>(&mut self, code: &'static str, msg: impl Into<String>, hint: &str) -> PR<T> {
        let span = self.span();
        self.diags.push(Diagnostic::error(code, span, msg).with_hint(hint));
        Err(())
    }
    fn unexpected<T>(&mut self, what: &str) -> PR<T> {
        let d = describe(self.peek());
        self.err("NVB1010", format!("expected {}, found {}", what, d))
    }
    fn expect_kw(&mut self, k: &str) -> PR<()> {
        if self.eat_kw(k) {
            Ok(())
        } else {
            self.unexpected(&format!("'{}'", k))
        }
    }
    fn expect_op(&mut self, o: &str) -> PR<()> {
        if self.eat_op(o) {
            Ok(())
        } else {
            self.unexpected(&format!("'{}'", o))
        }
    }
    fn expect_ident(&mut self) -> PR<(String, Span)> {
        if let Tok::Ident(_) = self.peek() {
            let t = self.advance();
            Ok((t.raw, t.span))
        } else {
            self.unexpected("an identifier")
        }
    }
    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Tok::Newline) {
            self.advance();
        }
    }
    fn end_stmt(&mut self) -> PR<()> {
        match self.peek() {
            Tok::Newline => {
                self.advance();
                Ok(())
            }
            Tok::Eof => Ok(()),
            _ => self.unexpected("end of line"),
        }
    }
    fn recover(&mut self) {
        while !matches!(self.peek(), Tok::Newline | Tok::Eof) {
            self.advance();
        }
        if matches!(self.peek(), Tok::Newline) {
            self.advance();
        }
    }
    fn at_block_end(&self) -> bool {
        match self.peek() {
            Tok::Eof => true,
            Tok::Kw(k) => matches!(*k, "end" | "else" | "elseif" | "case" | "next" | "loop" | "catch" | "finally"),
            _ => false,
        }
    }

    // ---------- program ----------
    pub fn parse_program(&mut self) -> Program {
        let mut prog = Program::default();
        loop {
            self.skip_newlines();
            if matches!(self.peek(), Tok::Eof) {
                break;
            }
            if self.at_kw("imports") {
                let r = self.parse_imports();
                match r {
                    Ok(i) => prog.imports.push(i),
                    Err(()) => self.recover(),
                }
                continue;
            }
            if self.at_block_end() {
                let d = describe(self.peek());
                let _ = self.err::<()>("NVB1011", format!("unexpected {} with no matching block", d));
                self.recover();
                continue;
            }
            match self.parse_stmt() {
                Ok(s) => prog.body.push(s),
                Err(()) => self.recover(),
            }
        }
        prog
    }

    fn parse_dotted(&mut self) -> PR<(String, Span)> {
        let (mut name, span) = self.expect_ident()?;
        while self.at_op(".") {
            self.advance();
            let (n, _) = self.expect_ident()?;
            name.push('.');
            name.push_str(&n);
        }
        Ok((name, span))
    }

    fn parse_imports(&mut self) -> PR<(String, Span)> {
        self.advance();
        let r = self.parse_dotted()?;
        self.end_stmt()?;
        Ok(r)
    }

    fn parse_block(&mut self) -> Vec<Stmt> {
        let mut out = Vec::new();
        loop {
            self.skip_newlines();
            if self.at_block_end() {
                break;
            }
            match self.parse_stmt() {
                Ok(s) => out.push(s),
                Err(()) => self.recover(),
            }
        }
        out
    }

    /// `(Of` follows
    fn at_of(&self) -> bool {
        self.at_op("(") && matches!(self.peek_at(1), Tok::Ident(s) if s.eq_ignore_ascii_case("of"))
    }

    /// `(Of T, U As Constraint)` or `<T, U>` after a generic declaration name.
    fn parse_type_params(&mut self) -> PR<Vec<TypeParam>> {
        let mut out = Vec::new();
        let angle = self.at_op("<");
        if !angle && !self.at_of() {
            return Ok(out);
        }
        self.advance();
        if !angle {
            self.advance();
        }
        loop {
            let (name, _) = self.expect_ident()?;
            let mut constraint = None;
            let mut new_constraint = false;
            if self.eat_kw("as") {
                if self.eat_kw("new") {
                    new_constraint = true;
                } else {
                    constraint = Some(self.parse_type()?);
                }
            }
            out.push(TypeParam { name, constraint, new_constraint });
            if !self.eat_op(",") {
                break;
            }
        }
        if angle {
            self.expect_op(">")?;
        } else {
            self.expect_op(")")?;
        }
        Ok(out)
    }

    fn expect_end_noeol(&mut self, what: &str) -> PR<()> {
        if !self.at_kw("end") {
            return self.err_hint("NVB1012", format!("missing 'End {}'", what), &format!("close the block with 'End {}'", what));
        }
        self.advance();
        if let Tok::Kw(k) = self.peek() {
            if k.eq_ignore_ascii_case(what) {
                self.advance();
                return Ok(());
            }
        }
        self.unexpected(&format!("'{}' after 'End'", what))
    }

    fn parse_lambda(&mut self) -> PR<Expr> {
        let span = self.span();
        let is_sub = self.at_kw("sub");
        self.advance();
        let mut params = Vec::new();
        self.expect_op("(")?;
        if !self.at_op(")") {
            loop {
                params.push(self.parse_param()?);
                if !self.eat_op(",") {
                    break;
                }
            }
        }
        self.expect_op(")")?;
        let ret = if !is_sub && self.eat_kw("as") { Some(self.parse_type()?) } else { None };
        let body;
        if self.at_eol() {
            // multi-line lambda: the statement that contains it consumes the final newline
            self.advance();
            body = self.parse_block();
            self.expect_end_noeol(if is_sub { "Sub" } else { "Function" })?;
        } else if is_sub {
            let sspan = self.span();
            let k = self.parse_simple_stmt_inline()?;
            body = vec![Stmt { kind: k, span: sspan }];
        } else {
            let e = self.parse_expr()?;
            let sp = e.span;
            body = vec![Stmt { kind: StmtKind::Return(Some(e)), span: sp }];
        }
        Ok(Expr::new(ExprKind::Lambda(Box::new(LambdaDecl { params, ret, is_sub, body, span, param_tys: Vec::new(), ret_ty: Ty::Unknown })), span))
    }

    fn parse_using(&mut self) -> PR<StmtKind> {
        self.advance();
        let (name, name_span) = self.expect_ident()?;
        let mut ty = None;
        let mut init = None;
        if self.eat_kw("as") {
            if self.at_kw("new") {
                let nspan = self.span();
                self.advance();
                let t = self.parse_type()?;
                let args = if self.at_op("(") { self.parse_args()? } else { Vec::new() };
                ty = Some(t.clone());
                init = Some(Expr::new(ExprKind::New(t, args), nspan));
            } else {
                ty = Some(self.parse_type()?);
            }
        }
        if self.eat_op("=") {
            init = Some(self.parse_expr()?);
        }
        if init.is_none() {
            return self.err("NVB1033", "'Using' needs an initial value: Using x = expr");
        }
        self.end_stmt()?;
        let body = self.parse_block();
        self.expect_end("Using")?;
        let decl = DimDecl { name, name_span, ty, init, is_const: false, is_global: false, qname: String::new(), resolved: Ty::Unknown };
        Ok(StmtKind::Using(UsingStmt { decl, body }))
    }

    fn parse_delegate(&mut self) -> PR<StmtKind> {
        let span = self.span();
        self.advance();
        let is_sub = match self.peek() {
            Tok::Kw("sub") => true,
            Tok::Kw("function") => false,
            _ => return self.unexpected("Sub or Function after 'Delegate'"),
        };
        self.advance();
        let (name, _) = self.expect_ident()?;
        let mut params = Vec::new();
        if self.eat_op("(") {
            if !self.at_op(")") {
                loop {
                    params.push(self.parse_param()?);
                    if !self.eat_op(",") {
                        break;
                    }
                }
            }
            self.expect_op(")")?;
        }
        let ret = if !is_sub && self.eat_kw("as") { Some(self.parse_type()?) } else { None };
        self.end_stmt()?;
        Ok(StmtKind::Delegate(DelegateDecl { name, span, params, ret, is_sub }))
    }

    fn expect_end(&mut self, what: &str) -> PR<()> {
        if !self.at_kw("end") {
            return self.err_hint(
                "NVB1012",
                format!("missing 'End {}'", what),
                &format!("close the block with 'End {}'", what),
            );
        }
        self.advance();
        if let Tok::Kw(k) = self.peek() {
            if k.eq_ignore_ascii_case(what) {
                self.advance();
                return self.end_stmt();
            }
        }
        self.unexpected(&format!("'{}' after 'End'", what))
    }

    // ---------- statements ----------
    fn not_implemented<T>(&mut self, what: &str) -> PR<T> {
        let span = self.span();
        self.diags.push(
            Diagnostic::error("NVB1090", span, format!("{} is not implemented yet in this NVB build", what))
                .with_hint("see docs/STATUS.md for the implementation status"),
        );
        Err(())
    }

    fn skip_block_of(&mut self, kw: &str) {
        // skip to the matching `End <kw>` line
        let mut depth = 0;
        loop {
            match self.peek() {
                Tok::Eof => return,
                Tok::Kw(k) if *k == kw => {
                    depth += 1;
                    self.advance();
                }
                Tok::Kw("end") => {
                    self.advance();
                    if self.at_kw(kw) {
                        depth -= 1;
                        self.advance();
                        if depth <= 0 {
                            return;
                        }
                    }
                }
                _ => {
                    self.advance();
                }
            }
        }
    }

    fn parse_stmt(&mut self) -> PR<Stmt> {
        let span = self.span();
        let kind = match self.peek().clone() {
            Tok::Op("<") => {
                self.advance();
                let (attr, aspan) = self.expect_ident()?;
                self.expect_op(">")?;
                self.skip_newlines();
                if !attr.eq_ignore_ascii_case("flags") {
                    self.diags.push(Diagnostic::error("NVB1031", aspan, format!("unknown attribute '{}' (only <Flags> is supported)", attr)));
                    return Err(());
                }
                let mut private_dummy = false;
                while let Tok::Kw(m) = self.peek() {
                    if matches!(*m, "public" | "private" | "friend" | "protected") {
                        private_dummy = true;
                        self.advance();
                    } else {
                        break;
                    }
                }
                let _ = private_dummy;
                if !self.at_kw("enum") {
                    return self.err("NVB1032", "the <Flags> attribute can only be applied to an Enum");
                }
                self.parse_enum(true)?
            }
            Tok::Kw(k) => match k {
                "dim" | "const" => self.parse_dim()?,
                "print" => {
                    let k = self.parse_print()?;
                    self.end_stmt()?;
                    k
                }
                "if" => self.parse_if()?,
                "select" => self.parse_select()?,
                "for" => self.parse_for()?,
                "while" => self.parse_while()?,
                "do" => self.parse_do()?,
                "exit" => {
                    self.advance();
                    let k = match self.peek() {
                        Tok::Kw("for") => ExitKind::For,
                        Tok::Kw("while") => ExitKind::While,
                        Tok::Kw("do") => ExitKind::Do,
                        Tok::Kw("function") => ExitKind::Function,
                        Tok::Kw("sub") => ExitKind::Sub,
                        _ => return self.unexpected("For, While, Do, Function or Sub after 'Exit'"),
                    };
                    self.advance();
                    self.end_stmt()?;
                    StmtKind::Exit(k)
                }
                "continue" => {
                    self.advance();
                    let k = match self.peek() {
                        Tok::Kw("for") => LoopKind::For,
                        Tok::Kw("while") => LoopKind::While,
                        Tok::Kw("do") => LoopKind::Do,
                        _ => return self.unexpected("For, While or Do after 'Continue'"),
                    };
                    self.advance();
                    self.end_stmt()?;
                    StmtKind::Continue(k)
                }
                "return" => {
                    self.advance();
                    let v = if self.at_eol() { None } else { Some(self.parse_expr()?) };
                    self.end_stmt()?;
                    StmtKind::Return(v)
                }
                "try" => self.parse_try()?,
                "throw" => {
                    self.advance();
                    let e = self.parse_expr()?;
                    self.end_stmt()?;
                    StmtKind::Throw(e)
                }
                "public" | "private" | "friend" | "protected" | "mustinherit" => {
                    let mut private = false;
                    let mut is_abstract = false;
                    while let Tok::Kw(m) = self.peek() {
                        match *m {
                            "private" => private = true,
                            "mustinherit" => is_abstract = true,
                            "public" | "friend" | "protected" => {}
                            _ => break,
                        }
                        self.advance();
                    }
                    match self.peek() {
                        Tok::Kw("async") => {
                            self.advance();
                            let mut st = match self.peek() {
                                Tok::Kw("function") | Tok::Kw("sub") => self.parse_func(private)?,
                                _ => return self.unexpected("Function or Sub after 'Async'"),
                            };
                            if let StmtKind::Func(f) = &mut st {
                                f.is_async = true;
                            }
                            st
                        }
                        Tok::Kw("function") | Tok::Kw("sub") => self.parse_func(private)?,
                        Tok::Kw("module") => self.parse_module()?,
                        Tok::Kw("dim") | Tok::Kw("const") => self.parse_dim()?,
                        Tok::Kw("class") => self.parse_class(false, is_abstract)?,
                        Tok::Kw("interface") => self.parse_class(true, false)?,
                        Tok::Kw("enum") => self.parse_enum(false)?,
                        Tok::Kw("delegate") => self.parse_delegate()?,
                        _ => return self.unexpected("Function, Sub, Module, Class, Interface, Enum, Delegate, Dim or Const after an access modifier"),
                    }
                }
                "function" | "sub" => self.parse_func(false)?,
                "module" => self.parse_module()?,
                "namespace" => self.parse_namespace()?,
                "class" => self.parse_class(false, false)?,
                "interface" => self.parse_class(true, false)?,
                "structure" => {
                    let e = self.not_implemented::<StmtKind>("Structure");
                    self.skip_block_of("structure");
                    return e.map(|k| Stmt { kind: k, span });
                }
                "enum" => self.parse_enum(false)?,
                "delegate" => self.parse_delegate()?,
                "using" => self.parse_using()?,
                "async" => {
                    self.advance();
                    let mut st = match self.peek() {
                        Tok::Kw("function") | Tok::Kw("sub") => self.parse_func(false)?,
                        _ => return self.unexpected("Function or Sub after 'Async'"),
                    };
                    if let StmtKind::Func(f) = &mut st {
                        f.is_async = true;
                    }
                    st
                }
                "imports" => return self.err("NVB1013", "'Imports' must appear at the top level of a file"),
                _ => self.parse_expr_or_assign()?,
            },
            _ => self.parse_expr_or_assign()?,
        };
        Ok(Stmt { kind, span })
    }

    fn parse_print(&mut self) -> PR<StmtKind> {
        self.advance();
        let mut args = Vec::new();
        if !self.at_eol() && !self.at_kw("else") {
            args.push(self.parse_expr()?);
            while self.eat_op(",") {
                args.push(self.parse_expr()?);
            }
        }
        Ok(StmtKind::Print(args))
    }

    fn starts_expr(&self) -> bool {
        match self.peek() {
            Tok::Ident(_) | Tok::Int(_) | Tok::Float(_) | Tok::Str(_) | Tok::Char(_) | Tok::Interp(_) => true,
            Tok::Kw(k) => matches!(*k, "true" | "false" | "nothing" | "not" | "new"),
            _ => false,
        }
    }

    /// Expression statement or assignment (no trailing end-of-statement handling for `simple`).
    fn parse_simple(&mut self) -> PR<StmtKind> {
        let lhs = self.parse_bp(23)?;
        let op = match self.peek() {
            Tok::Op("=") => Some(AssignOp::Set),
            Tok::Op("+=") => Some(AssignOp::Add),
            Tok::Op("-=") => Some(AssignOp::Sub),
            Tok::Op("*=") => Some(AssignOp::Mul),
            Tok::Op("/=") => Some(AssignOp::Div),
            Tok::Op("&=") => Some(AssignOp::Concat),
            _ => None,
        };
        if let Some(op) = op {
            if !matches!(lhs.kind, ExprKind::Ident(_) | ExprKind::Call(..) | ExprKind::Member(..)) {
                return self.err("NVB1020", "invalid assignment target");
            }
            self.advance();
            let value = self.parse_expr()?;
            return Ok(StmtKind::Assign { target: lhs, op, value });
        }
        // VB-style call without parentheses: `Greet "x", 1`
        if self.starts_expr() && matches!(lhs.kind, ExprKind::Ident(_) | ExprKind::Member(..)) {
            let span = lhs.span;
            let mut args = vec![Arg { name: None, value: self.parse_expr()? }];
            while self.eat_op(",") {
                args.push(Arg { name: None, value: self.parse_expr()? });
            }
            return Ok(StmtKind::Expr(Expr::new(ExprKind::Call(Box::new(lhs), args), span)));
        }
        match lhs.kind {
            ExprKind::Call(..) | ExprKind::Ident(_) | ExprKind::Member(..) | ExprKind::Await(..) => Ok(StmtKind::Expr(lhs)),
            _ => self.err("NVB1021", "this expression cannot be used as a statement"),
        }
    }

    fn parse_expr_or_assign(&mut self) -> PR<StmtKind> {
        let k = self.parse_simple()?;
        self.end_stmt()?;
        Ok(k)
    }

    fn parse_dim(&mut self) -> PR<StmtKind> {
        let is_const = self.at_kw("const");
        self.advance();
        let (name, name_span) = self.expect_ident()?;
        let mut ty = None;
        let mut init = None;
        if self.eat_kw("as") {
            if self.at_kw("new") {
                let nspan = self.span();
                self.advance();
                let t = self.parse_type()?;
                let args = if self.at_op("(") { self.parse_args()? } else { Vec::new() };
                ty = Some(t.clone());
                init = Some(Expr::new(ExprKind::New(t, args), nspan));
            } else {
                ty = Some(self.parse_type()?);
            }
        }
        if self.eat_op("=") {
            init = Some(self.parse_expr()?);
        }
        self.end_stmt()?;
        Ok(StmtKind::Dim(DimDecl {
            name,
            name_span,
            ty,
            init,
            is_const,
            is_global: false,
            qname: String::new(),
            resolved: Ty::Unknown,
        }))
    }

    fn parse_type(&mut self) -> PR<TypeRef> {
        let (name, span) = self.expect_ident()?;
        let mut args = Vec::new();
        if self.at_op("<") {
            self.advance();
            args.push(self.parse_type()?);
            while self.eat_op(",") {
                args.push(self.parse_type()?);
            }
            self.expect_op(">")?;
        } else if self.at_of() {
            self.advance();
            self.advance();
            args.push(self.parse_type()?);
            while self.eat_op(",") {
                args.push(self.parse_type()?);
            }
            self.expect_op(")")?;
        }
        let nullable = self.eat_op("?");
        Ok(TypeRef { name, args, nullable, span })
    }

    fn parse_if(&mut self) -> PR<StmtKind> {
        self.advance();
        let cond = self.parse_expr()?;
        self.expect_kw("then")?;
        // single-line If
        if !self.at_eol() {
            let sspan = self.span();
            let s = self.parse_simple_stmt_inline()?;
            let mut else_body = None;
            if self.eat_kw("else") {
                let espan = self.span();
                let e = self.parse_simple_stmt_inline()?;
                else_body = Some(vec![Stmt { kind: e, span: espan }]);
            }
            self.end_stmt()?;
            return Ok(StmtKind::If { branches: vec![(cond, vec![Stmt { kind: s, span: sspan }])], else_body });
        }
        self.end_stmt()?;
        let mut branches = vec![(cond, self.parse_block())];
        let mut else_body = None;
        loop {
            if self.at_kw("elseif") {
                self.advance();
                let c = self.parse_expr()?;
                self.expect_kw("then")?;
                self.end_stmt()?;
                let b = self.parse_block();
                branches.push((c, b));
            } else if self.at_kw("else") {
                self.advance();
                self.end_stmt()?;
                else_body = Some(self.parse_block());
                break;
            } else {
                break;
            }
        }
        self.expect_end("If")?;
        Ok(StmtKind::If { branches, else_body })
    }

    fn parse_simple_stmt_inline(&mut self) -> PR<StmtKind> {
        match self.peek() {
            Tok::Kw("print") => self.parse_print(),
            Tok::Kw("return") => {
                self.advance();
                let v = if self.at_eol() || self.at_kw("else") { None } else { Some(self.parse_expr()?) };
                Ok(StmtKind::Return(v))
            }
            Tok::Kw("throw") => {
                self.advance();
                Ok(StmtKind::Throw(self.parse_expr()?))
            }
            Tok::Kw("exit") => {
                self.advance();
                let k = match self.peek() {
                    Tok::Kw("for") => ExitKind::For,
                    Tok::Kw("while") => ExitKind::While,
                    Tok::Kw("do") => ExitKind::Do,
                    Tok::Kw("function") => ExitKind::Function,
                    Tok::Kw("sub") => ExitKind::Sub,
                    _ => return self.unexpected("For, While, Do, Function or Sub after 'Exit'"),
                };
                self.advance();
                Ok(StmtKind::Exit(k))
            }
            Tok::Kw("continue") => {
                self.advance();
                let k = match self.peek() {
                    Tok::Kw("for") => LoopKind::For,
                    Tok::Kw("while") => LoopKind::While,
                    Tok::Kw("do") => LoopKind::Do,
                    _ => return self.unexpected("For, While or Do after 'Continue'"),
                };
                self.advance();
                Ok(StmtKind::Continue(k))
            }
            Tok::Kw(_) => self.unexpected("a statement"),
            _ => self.parse_simple(),
        }
    }

    fn parse_select(&mut self) -> PR<StmtKind> {
        self.advance();
        self.expect_kw("case")?;
        let subject = self.parse_expr()?;
        self.end_stmt()?;
        self.skip_newlines();
        let mut cases = Vec::new();
        let mut else_body = None;
        while self.at_kw("case") {
            self.advance();
            if self.eat_kw("else") {
                self.end_stmt()?;
                else_body = Some(self.parse_block());
                break;
            }
            let mut items = Vec::new();
            loop {
                if self.eat_kw("is") {
                    let op = match self.peek() {
                        Tok::Op("=") => BinOp::Eq,
                        Tok::Op("<>") => BinOp::Ne,
                        Tok::Op("<") => BinOp::Lt,
                        Tok::Op("<=") => BinOp::Le,
                        Tok::Op(">") => BinOp::Gt,
                        Tok::Op(">=") => BinOp::Ge,
                        _ => return self.unexpected("a comparison operator after 'Is'"),
                    };
                    self.advance();
                    items.push(CaseItem::Is(op, self.parse_expr()?));
                } else {
                    let a = self.parse_expr()?;
                    if self.eat_kw("to") {
                        let b = self.parse_expr()?;
                        items.push(CaseItem::Range(a, b));
                    } else {
                        items.push(CaseItem::Value(a));
                    }
                }
                if !self.eat_op(",") {
                    break;
                }
            }
            self.end_stmt()?;
            let body = self.parse_block();
            cases.push(CaseClause { items, body });
            self.skip_newlines();
        }
        self.expect_end("Select")?;
        Ok(StmtKind::Select(SelectStmt { subject, cases, else_body }))
    }

    fn parse_for(&mut self) -> PR<StmtKind> {
        self.advance();
        if self.eat_kw("each") {
            let (var, var_span) = self.expect_ident()?;
            let var_ty = if self.eat_kw("as") { Some(self.parse_type()?) } else { None };
            self.expect_kw("in")?;
            let iter = self.parse_expr()?;
            self.end_stmt()?;
            let body = self.parse_block();
            self.expect_next()?;
            return Ok(StmtKind::ForEach(ForEachStmt { var, var_span, var_ty, iter, body, resolved: Ty::Unknown }));
        }
        let (var, var_span) = self.expect_ident()?;
        let var_ty = if self.eat_kw("as") { Some(self.parse_type()?) } else { None };
        self.expect_op("=")?;
        let start = self.parse_expr()?;
        self.expect_kw("to")?;
        let end = self.parse_expr()?;
        let step = if self.eat_kw("step") { Some(self.parse_expr()?) } else { None };
        self.end_stmt()?;
        let body = self.parse_block();
        self.expect_next()?;
        Ok(StmtKind::For(ForStmt { var, var_span, var_ty, start, end, step, body, resolved: Ty::Unknown }))
    }

    fn expect_next(&mut self) -> PR<()> {
        if !self.at_kw("next") {
            return self.err_hint("NVB1012", "missing 'Next'", "close the loop with 'Next'");
        }
        self.advance();
        if let Tok::Ident(_) = self.peek() {
            self.advance();
        }
        self.end_stmt()
    }

    fn parse_while(&mut self) -> PR<StmtKind> {
        self.advance();
        let cond = self.parse_expr()?;
        self.end_stmt()?;
        let body = self.parse_block();
        self.expect_end("While")?;
        Ok(StmtKind::While { cond, body })
    }

    fn parse_do(&mut self) -> PR<StmtKind> {
        self.advance();
        let mut cond = None;
        let mut until = false;
        let mut at_start = false;
        if self.at_kw("while") || self.at_kw("until") {
            until = self.at_kw("until");
            self.advance();
            cond = Some(self.parse_expr()?);
            at_start = true;
        }
        self.end_stmt()?;
        let body = self.parse_block();
        if !self.at_kw("loop") {
            return self.err_hint("NVB1012", "missing 'Loop'", "close the 'Do' block with 'Loop'");
        }
        self.advance();
        if !at_start && (self.at_kw("while") || self.at_kw("until")) {
            until = self.at_kw("until");
            self.advance();
            cond = Some(self.parse_expr()?);
        }
        self.end_stmt()?;
        Ok(StmtKind::Do(DoStmt { cond, until, at_start, body }))
    }

    fn parse_try(&mut self) -> PR<StmtKind> {
        self.advance();
        self.end_stmt()?;
        let body = self.parse_block();
        let mut catches = Vec::new();
        let mut finally = None;
        while self.at_kw("catch") {
            self.advance();
            let mut var = None;
            let mut var_span = Span::default();
            let mut ty = None;
            if let Tok::Ident(_) = self.peek() {
                let (n, sp) = self.expect_ident()?;
                var = Some(n);
                var_span = sp;
                if self.eat_kw("as") {
                    ty = Some(self.parse_type()?);
                }
            }
            self.end_stmt()?;
            let b = self.parse_block();
            catches.push(CatchClause { var, var_span, ty, body: b });
        }
        if self.at_kw("finally") {
            self.advance();
            self.end_stmt()?;
            finally = Some(self.parse_block());
        }
        self.expect_end("Try")?;
        if catches.is_empty() && finally.is_none() {
            return self.err("NVB1014", "'Try' needs at least one 'Catch' or a 'Finally'");
        }
        Ok(StmtKind::Try(TryStmt { body, catches, finally }))
    }

    fn parse_func(&mut self, private: bool) -> PR<StmtKind> {
        let span = self.span();
        let is_sub = self.at_kw("sub");
        self.advance();
        let (name, _) = self.expect_ident()?;
        let type_params = self.parse_type_params()?;
        let mut params = Vec::new();
        if self.eat_op("(") {
            if !self.at_op(")") {
                loop {
                    params.push(self.parse_param()?);
                    if !self.eat_op(",") {
                        break;
                    }
                }
            }
            self.expect_op(")")?;
        }
        let ret = if !is_sub && self.eat_kw("as") { Some(self.parse_type()?) } else { None };
        self.end_stmt()?;
        let body = self.parse_block();
        self.expect_end(if is_sub { "Sub" } else { "Function" })?;
        Ok(StmtKind::Func(FuncDecl {
            name,
            span,
            params,
            ret,
            is_sub,
            private,
            is_async: false,
            type_params,
            body,
            qname: String::new(),
            param_tys: Vec::new(),
            ret_ty: Ty::Unknown,
        }))
    }

    fn parse_param(&mut self) -> PR<Param> {
        let mut byref = false;
        let mut optional = false;
        let mut param_array = false;
        loop {
            if self.eat_kw("byref") {
                byref = true;
            } else if self.eat_kw("byval") {
            } else if self.eat_kw("optional") {
                optional = true;
            } else if self.eat_kw("paramarray") {
                param_array = true;
            } else {
                break;
            }
        }
        let (name, span) = self.expect_ident()?;
        let mut array_suffix = false;
        if self.at_op("(") && matches!(self.peek_at(1), Tok::Op(")")) {
            self.advance();
            self.advance();
            array_suffix = true;
        }
        let ty = if self.eat_kw("as") { Some(self.parse_type()?) } else { None };
        let default = if self.eat_op("=") { Some(self.parse_expr()?) } else { None };
        Ok(Param { name, span, ty, byref, optional, param_array, array_suffix, default })
    }

    fn parse_module(&mut self) -> PR<StmtKind> {
        let span = self.span();
        self.advance();
        let (name, _) = self.expect_ident()?;
        self.end_stmt()?;
        let members = self.parse_block();
        self.expect_end("Module")?;
        Ok(StmtKind::Module(ModuleDecl { name, span, members }))
    }

    fn parse_namespace(&mut self) -> PR<StmtKind> {
        let span = self.span();
        self.advance();
        let (name, _) = self.parse_dotted()?;
        self.end_stmt()?;
        let members = self.parse_block();
        self.expect_end("Namespace")?;
        Ok(StmtKind::Namespace(NamespaceDecl { name, span, members }))
    }



    fn parse_enum(&mut self, flags: bool) -> PR<StmtKind> {
        let span = self.span();
        self.advance();
        let (name, _) = self.expect_ident()?;
        let underlying = if self.eat_kw("as") { Some(self.parse_type()?) } else { None };
        self.end_stmt()?;
        let mut members = Vec::new();
        loop {
            self.skip_newlines();
            if self.at_kw("end") || matches!(self.peek(), Tok::Eof) {
                break;
            }
            let r = (|| -> PR<EnumMember> {
                let (mname, mspan) = self.expect_ident()?;
                let value = if self.eat_op("=") { Some(self.parse_expr()?) } else { None };
                self.end_stmt()?;
                Ok(EnumMember { name: mname, span: mspan, value })
            })();
            match r {
                Ok(m) => members.push(m),
                Err(()) => self.recover(),
            }
        }
        self.expect_end("Enum")?;
        Ok(StmtKind::Enum(EnumDecl { name, span, underlying, flags, members }))
    }

    // ---------- classes ----------
    fn parse_class(&mut self, is_interface: bool, is_abstract: bool) -> PR<StmtKind> {
        let span = self.span();
        self.advance();
        let (name, _) = self.expect_ident()?;
        let type_params = self.parse_type_params()?;
        self.end_stmt()?;
        let mut base = None;
        let mut implements = Vec::new();
        let mut members = Vec::new();
        loop {
            self.skip_newlines();
            if self.at_kw("end") || matches!(self.peek(), Tok::Eof) {
                break;
            }
            match self.parse_class_member(is_interface, &mut base, &mut implements) {
                Ok(Some(m)) => members.push(m),
                Ok(None) => {}
                Err(()) => self.recover(),
            }
        }
        self.expect_end(if is_interface { "Interface" } else { "Class" })?;
        Ok(StmtKind::Class(ClassDecl { name, span, is_interface, is_abstract, base, implements, type_params, members }))
    }

    fn parse_class_member(&mut self, is_interface: bool, base: &mut Option<TypeRef>, implements: &mut Vec<TypeRef>) -> PR<Option<Member>> {
        let span = self.span();
        if self.at_kw("inherits") {
            self.advance();
            let t = self.parse_type()?;
            if is_interface {
                implements.push(t);
            } else if base.is_some() {
                return self.err("NVB1030", "a class can inherit from only one base class");
            } else {
                *base = Some(t);
            }
            self.end_stmt()?;
            return Ok(None);
        }
        if self.at_kw("implements") {
            self.advance();
            implements.push(self.parse_type()?);
            while self.eat_op(",") {
                implements.push(self.parse_type()?);
            }
            self.end_stmt()?;
            return Ok(None);
        }
        let mut access = Access::Public;
        let mut shared = false;
        let mut modifier = MethodMod::Normal;
        let mut is_async = false;
        loop {
            match self.peek() {
                Tok::Kw("async") => is_async = true,
                Tok::Kw("public") => access = Access::Public,
                Tok::Kw("private") => access = Access::Private,
                Tok::Kw("protected") => access = Access::Protected,
                Tok::Kw("friend") => access = Access::Friend,
                Tok::Kw("shared") => shared = true,
                Tok::Kw("overridable") => modifier = MethodMod::Overridable,
                Tok::Kw("overrides") => modifier = MethodMod::Overrides,
                Tok::Kw("mustoverride") => modifier = MethodMod::MustOverride,
                _ => break,
            }
            self.advance();
        }
        let kind = match self.peek().clone() {
            Tok::Kw("sub") | Tok::Kw("function") => {
                let bodyless = is_interface || modifier == MethodMod::MustOverride;
                let mut f = self.parse_method(bodyless)?;
                f.is_async = is_async;
                MemberKind::Method(f)
            }
            Tok::Kw("property") => {
                self.advance();
                MemberKind::Property(self.parse_field_rest(false)?)
            }
            Tok::Kw("dim") => {
                self.advance();
                MemberKind::Field(self.parse_field_rest(false)?)
            }
            Tok::Kw("const") => {
                self.advance();
                MemberKind::Field(self.parse_field_rest(true)?)
            }
            Tok::Ident(_) => MemberKind::Field(self.parse_field_rest(false)?),
            _ => return self.unexpected("a member declaration (Sub, Function, Property, Dim, Const)"),
        };
        Ok(Some(Member { access, shared, modifier, span, kind }))
    }

    fn parse_field_rest(&mut self, is_const: bool) -> PR<FieldDecl> {
        let (name, name_span) = self.expect_ident()?;
        let mut ty = None;
        let mut init = None;
        if self.eat_kw("as") {
            if self.at_kw("new") {
                let nspan = self.span();
                self.advance();
                let t = self.parse_type()?;
                let args = if self.at_op("(") { self.parse_args()? } else { Vec::new() };
                ty = Some(t.clone());
                init = Some(Expr::new(ExprKind::New(t, args), nspan));
            } else {
                ty = Some(self.parse_type()?);
            }
        }
        if self.eat_op("=") {
            init = Some(self.parse_expr()?);
        }
        self.end_stmt()?;
        Ok(FieldDecl { name, name_span, ty, init, is_const, resolved: Ty::Unknown })
    }

    fn parse_method(&mut self, bodyless: bool) -> PR<FuncDecl> {
        let span = self.span();
        let is_sub = self.at_kw("sub");
        self.advance();
        let name = if self.at_kw("new") {
            self.advance();
            "New".to_string()
        } else {
            self.expect_ident()?.0
        };
        let type_params = self.parse_type_params()?;
        let mut params = Vec::new();
        if self.eat_op("(") {
            if !self.at_op(")") {
                loop {
                    params.push(self.parse_param()?);
                    if !self.eat_op(",") {
                        break;
                    }
                }
            }
            self.expect_op(")")?;
        }
        let ret = if !is_sub && self.eat_kw("as") { Some(self.parse_type()?) } else { None };
        self.end_stmt()?;
        let body = if bodyless {
            Vec::new()
        } else {
            let b = self.parse_block();
            self.expect_end(if is_sub { "Sub" } else { "Function" })?;
            b
        };
        Ok(FuncDecl { name, span, params, ret, is_sub, private: false, is_async: false, type_params, body, qname: String::new(), param_tys: Vec::new(), ret_ty: Ty::Unknown })
    }

    // ---------- expressions ----------
    pub fn parse_expr(&mut self) -> PR<Expr> {
        self.parse_bp(0)
    }

    fn binop(&self) -> Option<(BinOp, u8, u8)> {
        Some(match self.peek() {
            Tok::Op("??") => (BinOp::Coalesce, 1, 1),
            Tok::Kw("or") => (BinOp::Or, 2, 3),
            Tok::Kw("orelse") => (BinOp::OrElse, 2, 3),
            Tok::Kw("xor") => (BinOp::Xor, 2, 3),
            Tok::Kw("and") => (BinOp::And, 4, 5),
            Tok::Kw("andalso") => (BinOp::AndAlso, 4, 5),
            Tok::Op("=") => (BinOp::Eq, 7, 8),
            Tok::Op("<>") => (BinOp::Ne, 7, 8),
            Tok::Op("<") => (BinOp::Lt, 7, 8),
            Tok::Op("<=") => (BinOp::Le, 7, 8),
            Tok::Op(">") => (BinOp::Gt, 7, 8),
            Tok::Op(">=") => (BinOp::Ge, 7, 8),
            Tok::Op("&") => (BinOp::Concat, 9, 10),
            Tok::Op("+") => (BinOp::Add, 11, 12),
            Tok::Op("-") => (BinOp::Sub, 11, 12),
            Tok::Kw("mod") => (BinOp::Mod, 13, 14),
            Tok::Op("\\") => (BinOp::IntDiv, 15, 16),
            Tok::Op("*") => (BinOp::Mul, 17, 18),
            Tok::Op("/") => (BinOp::Div, 17, 18),
            Tok::Op("^") => (BinOp::Pow, 21, 22),
            _ => return None,
        })
    }

    fn parse_bp(&mut self, min: u8) -> PR<Expr> {
        let mut lhs = self.parse_prefix()?;
        while let Some((op, l, r)) = self.binop() {
            if l < min {
                break;
            }
            let span = self.span();
            self.advance();
            let rhs = self.parse_bp(r)?;
            lhs = Expr::new(ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)), span);
        }
        Ok(lhs)
    }

    fn parse_prefix(&mut self) -> PR<Expr> {
        let span = self.span();
        match self.peek() {
            Tok::Op("-") => {
                self.advance();
                let e = self.parse_bp(19)?;
                // fold negative literals
                return Ok(match e.kind {
                    ExprKind::Int(v) => Expr::new(ExprKind::Int(-v), span),
                    ExprKind::Float(v) => Expr::new(ExprKind::Float(-v), span),
                    _ => Expr::new(ExprKind::Unary(UnOp::Neg, Box::new(e)), span),
                });
            }
            Tok::Op("+") => {
                self.advance();
                let e = self.parse_bp(19)?;
                return Ok(Expr::new(ExprKind::Unary(UnOp::Plus, Box::new(e)), span));
            }
            Tok::Kw("await") => {
                self.advance();
                let e = self.parse_bp(19)?;
                return Ok(Expr::new(ExprKind::Await(Box::new(e)), span));
            }
            Tok::Kw("not") => {
                self.advance();
                let e = self.parse_bp(7)?;
                return Ok(Expr::new(ExprKind::Unary(UnOp::Not, Box::new(e)), span));
            }
            _ => {}
        }
        let prim = self.parse_primary()?;
        self.parse_postfix(prim)
    }

    fn parse_primary(&mut self) -> PR<Expr> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Int(v) => {
                self.advance();
                Ok(Expr::new(ExprKind::Int(v), span))
            }
            Tok::Float(v) => {
                self.advance();
                Ok(Expr::new(ExprKind::Float(v), span))
            }
            Tok::Str(s) => {
                self.advance();
                Ok(Expr::new(ExprKind::Str(s), span))
            }
            Tok::Char(c) => {
                self.advance();
                Ok(Expr::new(ExprKind::Char(c), span))
            }
            Tok::Interp(parts) => {
                self.advance();
                let mut out = Vec::new();
                for p in parts {
                    match p {
                        IPart::Lit(s) => out.push(InterpPart::Lit(s)),
                        IPart::Code(code, cspan) => {
                            let (mut toks, ld) = lex(&code);
                            for t in toks.iter_mut() {
                                if t.span.line == 1 {
                                    t.span.col += cspan.col - 1;
                                }
                                t.span.line += cspan.line - 1;
                            }
                            self.diags.extend(ld.into_iter().map(|mut d| {
                                d.span = cspan;
                                d
                            }));
                            let mut sub = Parser::new(toks);
                            let e = sub.parse_expr();
                            let trailing_ok = matches!(sub.peek(), Tok::Newline | Tok::Eof);
                            self.diags.append(&mut sub.diags);
                            match e {
                                Ok(e) if trailing_ok => out.push(InterpPart::Expr(e)),
                                Ok(_) => {
                                    self.diags.push(Diagnostic::error(
                                        "NVB1015",
                                        cspan,
                                        "unexpected tokens inside '{...}' of an interpolated string",
                                    ));
                                    return Err(());
                                }
                                Err(()) => return Err(()),
                            }
                        }
                    }
                }
                Ok(Expr::new(ExprKind::Interp(out), span))
            }
            Tok::Ident(n) if matches!(n.to_lowercase().as_str(), "ctype" | "directcast" | "trycast") && matches!(self.peek_at(1), Tok::Op("(")) => {
                let is_try = n.eq_ignore_ascii_case("trycast");
                self.advance();
                self.advance();
                let e = self.parse_expr()?;
                self.expect_op(",")?;
                let t = self.parse_type()?;
                self.expect_op(")")?;
                Ok(Expr::new(ExprKind::Cast(Box::new(e), t, is_try), span))
            }
            Tok::Kw("typeof") => {
                self.advance();
                let e = self.parse_bp(11)?;
                self.expect_kw("is")?;
                let t = self.parse_type()?;
                Ok(Expr::new(ExprKind::TypeOf(Box::new(e), t), span))
            }
            Tok::Ident(n) => {
                self.advance();
                let raw = self.toks[self.pos - 1].raw.clone();
                let _ = n;
                Ok(Expr::new(ExprKind::Ident(raw), span))
            }
            Tok::Kw("true") => {
                self.advance();
                Ok(Expr::new(ExprKind::Bool(true), span))
            }
            Tok::Kw("false") => {
                self.advance();
                Ok(Expr::new(ExprKind::Bool(false), span))
            }
            Tok::Kw("nothing") => {
                self.advance();
                Ok(Expr::new(ExprKind::Nothing, span))
            }
            Tok::Kw("new") => {
                self.advance();
                let t = self.parse_type()?;
                let args = if self.at_op("(") { self.parse_args()? } else { Vec::new() };
                Ok(Expr::new(ExprKind::New(t, args), span))
            }
            Tok::Kw("me") => {
                self.advance();
                Ok(Expr::new(ExprKind::Ident("Me".to_string()), span))
            }
            Tok::Kw("mybase") => {
                self.advance();
                Ok(Expr::new(ExprKind::Ident("MyBase".to_string()), span))
            }
            Tok::Kw("function") | Tok::Kw("sub") => self.parse_lambda(),
            Tok::Kw("await") => self.not_implemented("Async/Await"),
            Tok::Op("(") => {
                self.advance();
                let e = self.parse_expr()?;
                self.expect_op(")")?;
                Ok(e)
            }
            Tok::Op("[") => {
                self.advance();
                let mut items = Vec::new();
                if !self.at_op("]") {
                    loop {
                        items.push(self.parse_expr()?);
                        if !self.eat_op(",") {
                            break;
                        }
                    }
                }
                self.expect_op("]")?;
                Ok(Expr::new(ExprKind::ArrayLit(items), span))
            }
            _ => self.unexpected("an expression"),
        }
    }

    fn parse_args(&mut self) -> PR<Vec<Arg>> {
        self.expect_op("(")?;
        let mut args = Vec::new();
        if !self.at_op(")") {
            loop {
                if matches!(self.peek(), Tok::Ident(_)) && matches!(self.peek_at(1), Tok::Op(":=")) {
                    let (n, _) = self.expect_ident()?;
                    self.advance();
                    let v = self.parse_expr()?;
                    args.push(Arg { name: Some(n), value: v });
                } else {
                    let v = self.parse_expr()?;
                    args.push(Arg { name: None, value: v });
                }
                if !self.eat_op(",") {
                    break;
                }
            }
        }
        self.expect_op(")")?;
        Ok(args)
    }

    fn parse_postfix(&mut self, mut e: Expr) -> PR<Expr> {
        loop {
            let span = self.span();
            if self.at_op(".") || self.at_op("?.") {
                let nullc = self.at_op("?.");
                self.advance();
                let name = match self.peek() {
                    Tok::Ident(_) | Tok::Kw(_) => self.raw(),
                    _ => return self.unexpected("a member name"),
                };
                self.advance();
                e = Expr::new(ExprKind::Member(Box::new(e), name, nullc), span);
            } else if self.at_op("(") {
                let args = self.parse_args()?;
                let sp = e.span;
                e = Expr::new(ExprKind::Call(Box::new(e), args), sp);
            } else {
                break;
            }
        }
        Ok(e)
    }
}
