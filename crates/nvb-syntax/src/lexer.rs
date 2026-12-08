use crate::diag::*;

#[derive(Debug, Clone, PartialEq)]
pub enum IPart {
    Lit(String),
    Code(String, Span),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Ident(String),
    Kw(&'static str),
    Int(i64),
    Float(f64),
    Str(String),
    Char(char),
    Interp(Vec<IPart>),
    Op(&'static str),
    Newline,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
    /// Original spelling for identifiers and keywords.
    pub raw: String,
}

pub const KEYWORDS: &[&str] = &[
    "dim", "const", "as", "if", "then", "elseif", "else", "end", "select", "case", "is", "for", "to",
    "step", "next", "each", "in", "while", "do", "loop", "until", "exit", "continue", "function", "sub",
    "return", "byref", "byval", "optional", "paramarray", "module", "namespace", "imports", "public",
    "private", "protected", "friend", "class", "interface", "structure", "enum", "new", "try", "catch",
    "finally", "throw", "and", "or", "not", "xor", "andalso", "orelse", "mod", "true", "false",
    "nothing", "print", "async", "await", "inherits", "implements", "overridable", "overrides",
    "mustinherit", "mustoverride", "shared", "property", "me", "mybase", "delegate", "typeof", "using",
];

fn keyword(lower: &str) -> Option<&'static str> {
    KEYWORDS.iter().copied().find(|k| *k == lower)
}

struct Lexer {
    c: Vec<char>,
    i: usize,
    line: u32,
    col: u32,
    depth: i32,
    /// for every open bracket: is it the parameter list of a lambda (`Function(` / `Sub(`)?
    paren_kinds: Vec<bool>,
    /// token index of the `)` that closed the most recent lambda parameter list
    lambda_hdr: Option<usize>,
    /// paren depths saved while inside multi-line lambda bodies
    lambda_stack: Vec<i32>,
    toks: Vec<Token>,
    diags: Vec<Diagnostic>,
}

impl Lexer {
    fn peek(&self, off: usize) -> Option<char> {
        self.c.get(self.i + off).copied()
    }
    fn span(&self) -> Span {
        Span { line: self.line, col: self.col }
    }
    fn bump(&mut self) -> Option<char> {
        let ch = self.c.get(self.i).copied()?;
        self.i += 1;
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }
    fn push(&mut self, tok: Tok, span: Span, raw: String) {
        self.toks.push(Token { tok, span, raw });
    }
    fn err(&mut self, code: &'static str, span: Span, msg: impl Into<String>) {
        self.diags.push(Diagnostic::error(code, span, msg));
    }

    fn lex_number(&mut self) {
        let span = self.span();
        let mut s = String::new();
        while let Some(ch) = self.peek(0) {
            if ch.is_ascii_digit() {
                s.push(ch);
                self.bump();
            } else {
                break;
            }
        }
        let mut is_float = false;
        if self.peek(0) == Some('.') && self.peek(1).map_or(false, |d| d.is_ascii_digit()) {
            is_float = true;
            s.push('.');
            self.bump();
            while let Some(ch) = self.peek(0) {
                if ch.is_ascii_digit() {
                    s.push(ch);
                    self.bump();
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(0), Some('e') | Some('E')) {
            let sign = matches!(self.peek(1), Some('+') | Some('-'));
            let dpos = if sign { 2 } else { 1 };
            if self.peek(dpos).map_or(false, |d| d.is_ascii_digit()) {
                is_float = true;
                s.push('e');
                self.bump();
                if sign {
                    s.push(self.bump().unwrap());
                }
                while let Some(ch) = self.peek(0) {
                    if ch.is_ascii_digit() {
                        s.push(ch);
                        self.bump();
                    } else {
                        break;
                    }
                }
            }
        }
        if is_float {
            match s.parse::<f64>() {
                Ok(v) => self.push(Tok::Float(v), span, s),
                Err(_) => self.err("NVB1003", span, format!("invalid number literal '{}'", s)),
            }
        } else {
            match s.parse::<i64>() {
                Ok(v) => self.push(Tok::Int(v), span, s),
                Err(_) => self.err("NVB1003", span, format!("integer literal '{}' is too large", s)),
            }
        }
    }

    fn lex_string(&mut self) {
        let span = self.span();
        self.bump(); // opening quote
        let mut s = String::new();
        loop {
            match self.peek(0) {
                None | Some('\n') => {
                    self.err("NVB1001", span, "unterminated string literal");
                    return;
                }
                Some('"') => {
                    if self.peek(1) == Some('"') {
                        s.push('"');
                        self.bump();
                        self.bump();
                    } else {
                        self.bump();
                        break;
                    }
                }
                Some('\r') => {
                    self.bump();
                }
                Some(ch) => {
                    s.push(ch);
                    self.bump();
                }
            }
        }
        // "x"c character literal
        if matches!(self.peek(0), Some('c') | Some('C'))
            && !self.peek(1).map_or(false, |n| n.is_alphanumeric() || n == '_')
        {
            self.bump();
            let mut it = s.chars();
            match (it.next(), it.next()) {
                (Some(ch), None) => self.push(Tok::Char(ch), span, s),
                _ => self.err("NVB1004", span, "a Char literal must contain exactly one character"),
            }
            return;
        }
        self.push(Tok::Str(s.clone()), span, s);
    }

    fn lex_interp(&mut self) {
        let span = self.span();
        self.bump(); // $
        self.bump(); // "
        let mut parts: Vec<IPart> = Vec::new();
        let mut lit = String::new();
        loop {
            match self.peek(0) {
                None | Some('\n') => {
                    self.err("NVB1001", span, "unterminated interpolated string");
                    return;
                }
                Some('"') => {
                    if self.peek(1) == Some('"') {
                        lit.push('"');
                        self.bump();
                        self.bump();
                    } else {
                        self.bump();
                        break;
                    }
                }
                Some('{') => {
                    if self.peek(1) == Some('{') {
                        lit.push('{');
                        self.bump();
                        self.bump();
                    } else {
                        self.bump();
                        let cspan = self.span();
                        let mut code = String::new();
                        let mut depth = 1;
                        let mut in_str = false;
                        loop {
                            match self.peek(0) {
                                None | Some('\n') => {
                                    self.err("NVB1001", span, "unterminated '{' in interpolated string");
                                    return;
                                }
                                Some(ch) => {
                                    if in_str {
                                        if ch == '"' {
                                            in_str = false;
                                        }
                                    } else if ch == '"' {
                                        in_str = true;
                                    } else if ch == '{' {
                                        depth += 1;
                                    } else if ch == '}' {
                                        depth -= 1;
                                        if depth == 0 {
                                            self.bump();
                                            break;
                                        }
                                    }
                                    code.push(ch);
                                    self.bump();
                                }
                            }
                        }
                        if !lit.is_empty() {
                            parts.push(IPart::Lit(std::mem::take(&mut lit)));
                        }
                        parts.push(IPart::Code(code, cspan));
                    }
                }
                Some('}') => {
                    if self.peek(1) == Some('}') {
                        self.bump();
                    }
                    lit.push('}');
                    self.bump();
                }
                Some('\r') => {
                    self.bump();
                }
                Some(ch) => {
                    lit.push(ch);
                    self.bump();
                }
            }
        }
        if !lit.is_empty() || parts.is_empty() {
            parts.push(IPart::Lit(lit));
        }
        self.push(Tok::Interp(parts), span, String::new());
    }

    fn run(&mut self) {
        while let Some(ch) = self.peek(0) {
            let span = self.span();
            match ch {
                ' ' | '\t' | '\r' => {
                    self.bump();
                }
                '\n' => {
                    self.bump();
                    // `Function(x)` + newline inside brackets starts a multi-line lambda body
                    if let Some(i) = self.lambda_hdr {
                        let after_hdr = i + 1 == self.toks.len() || matches!(self.toks.get(i + 1).map(|t| &t.tok), Some(Tok::Kw("as")));
                        if after_hdr {
                            self.lambda_stack.push(self.depth);
                            self.depth = 0;
                            self.lambda_hdr = None;
                        }
                    }
                    if self.depth <= 0 && !matches!(self.toks.last().map(|t| &t.tok), Some(Tok::Newline) | None) {
                        self.push(Tok::Newline, span, String::new());
                    }
                }
                '\'' => {
                    while let Some(c) = self.peek(0) {
                        if c == '\n' {
                            break;
                        }
                        self.bump();
                    }
                }
                '_' if self.i > 0 && matches!(self.c[self.i - 1], ' ' | '\t') && self.is_continuation() => {
                    while let Some(c) = self.bump() {
                        if c == '\n' {
                            break;
                        }
                    }
                }
                c if c.is_ascii_digit() => self.lex_number(),
                '"' => self.lex_string(),
                '$' if self.peek(1) == Some('"') => self.lex_interp(),
                c if c.is_alphabetic() || c == '_' => {
                    let mut s = String::new();
                    while let Some(c) = self.peek(0) {
                        if c.is_alphanumeric() || c == '_' {
                            s.push(c);
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    let lower = s.to_lowercase();
                    match keyword(&lower) {
                        Some(k) => {
                            let prev_end = matches!(self.toks.last().map(|t| &t.tok), Some(Tok::Kw("end")));
                            self.push(Tok::Kw(k), span, s);
                            if prev_end && (k == "function" || k == "sub") {
                                if let Some(d) = self.lambda_stack.pop() {
                                    self.depth = d;
                                }
                            }
                        }
                        None => self.push(Tok::Ident(s.clone()), span, s),
                    }
                }
                _ => self.lex_op(span),
            }
        }
        let span = self.span();
        if !matches!(self.toks.last().map(|t| &t.tok), Some(Tok::Newline) | None) {
            self.push(Tok::Newline, span, String::new());
        }
        self.push(Tok::Eof, span, String::new());
    }

    fn is_continuation(&self) -> bool {
        let mut j = self.i + 1;
        while j < self.c.len() {
            match self.c[j] {
                ' ' | '\t' | '\r' => j += 1,
                '\n' => return true,
                _ => return false,
            }
        }
        true
    }

    fn lex_op(&mut self, span: Span) {
        let c0 = self.peek(0).unwrap();
        let c1 = self.peek(1);
        let two: Option<&'static str> = match (c0, c1) {
            ('<', Some('>')) => Some("<>"),
            ('<', Some('=')) => Some("<="),
            ('>', Some('=')) => Some(">="),
            ('+', Some('=')) => Some("+="),
            ('-', Some('=')) => Some("-="),
            ('*', Some('=')) => Some("*="),
            ('/', Some('=')) => Some("/="),
            ('&', Some('=')) => Some("&="),
            ('?', Some('.')) => Some("?."),
            ('?', Some('?')) => Some("??"),
            (':', Some('=')) => Some(":="),
            _ => None,
        };
        if let Some(op) = two {
            self.bump();
            self.bump();
            self.push(Tok::Op(op), span, op.to_string());
            return;
        }
        let one: Option<&'static str> = match c0 {
            '+' => Some("+"),
            '-' => Some("-"),
            '*' => Some("*"),
            '/' => Some("/"),
            '\\' => Some("\\"),
            '^' => Some("^"),
            '&' => Some("&"),
            '=' => Some("="),
            '<' => Some("<"),
            '>' => Some(">"),
            '(' => Some("("),
            ')' => Some(")"),
            '[' => Some("["),
            ']' => Some("]"),
            ',' => Some(","),
            '.' => Some("."),
            '?' => Some("?"),
            _ => None,
        };
        self.bump();
        match one {
            Some(op) => {
                if op == "(" || op == "[" {
                    self.depth += 1;
                    let lambda = op == "(" && matches!(self.toks.last().map(|t| &t.tok), Some(Tok::Kw("function")) | Some(Tok::Kw("sub")));
                    self.paren_kinds.push(lambda);
                } else if op == ")" || op == "]" {
                    self.depth = (self.depth - 1).max(0);
                    let was_lambda = self.paren_kinds.pop().unwrap_or(false);
                    self.push(Tok::Op(op), span, op.to_string());
                    if was_lambda && op == ")" {
                        self.lambda_hdr = Some(self.toks.len() - 1);
                    }
                    return;
                }
                self.push(Tok::Op(op), span, op.to_string());
            }
            None => self.err("NVB1002", span, format!("unexpected character '{}'", c0)),
        }
    }
}

pub fn lex(src: &str) -> (Vec<Token>, Vec<Diagnostic>) {
    let mut lx = Lexer {
        c: src.chars().collect(),
        i: 0,
        line: 1,
        col: 1,
        depth: 0,
        paren_kinds: Vec::new(),
        lambda_hdr: None,
        lambda_stack: Vec::new(),
        toks: Vec::new(),
        diags: Vec::new(),
    };
    lx.run();
    (lx.toks, lx.diags)
}
