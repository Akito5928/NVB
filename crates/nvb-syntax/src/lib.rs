//! NVB syntax: diagnostics, lexer, AST and parser.
pub mod ast;
pub mod diag;
pub mod lexer;
pub mod parser;

pub use ast::*;
pub use diag::*;

/// Lex and parse a source file. Returns the program, or every syntax error found.
pub fn parse_source(src: &str) -> Result<Program, Vec<Diagnostic>> {
    let (toks, mut diags) = lexer::lex(src);
    let mut p = parser::Parser::new(toks);
    let prog = p.parse_program();
    diags.extend(p.diags);
    if diags.iter().any(|d| d.severity == Severity::Error) {
        Err(diags)
    } else {
        Ok(prog)
    }
}

#[cfg(test)]
mod tests {
    use super::lexer::*;
    use super::*;

    fn toks(src: &str) -> Vec<Tok> {
        lex(src).0.into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn keywords_are_case_insensitive() {
        assert_eq!(toks("DIM x"), vec![Tok::Kw("dim"), Tok::Ident("x".into()), Tok::Newline, Tok::Eof]);
        assert_eq!(toks("dIm")[0], Tok::Kw("dim"));
    }

    #[test]
    fn comments_and_continuations() {
        let t = toks("a = 1 ' comment\nb = 2 + _\n  3\n");
        assert!(!t.iter().any(|t| matches!(t, Tok::Str(_))));
        // `b = 2 + 3` is a single logical line
        assert_eq!(t.iter().filter(|t| **t == Tok::Newline).count(), 2);
    }

    #[test]
    fn newlines_inside_parentheses_are_ignored() {
        let t = toks("f(1,\n 2)\n");
        assert_eq!(t.iter().filter(|t| **t == Tok::Newline).count(), 1);
    }

    #[test]
    fn string_escapes_and_chars() {
        assert_eq!(toks("\"a\"\"b\"")[0], Tok::Str("a\"b".into()));
        assert_eq!(toks("\"x\"c")[0], Tok::Char('x'));
    }

    #[test]
    fn numbers() {
        assert_eq!(toks("42")[0], Tok::Int(42));
        assert_eq!(toks("1.5")[0], Tok::Float(1.5));
        assert_eq!(toks("1e3")[0], Tok::Float(1000.0));
    }

    #[test]
    fn unterminated_string_reports_position() {
        let (_, d) = lex("x = \"abc");
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].code, "NVB1001");
        assert_eq!((d[0].span.line, d[0].span.col), (1, 5));
    }

    #[test]
    fn parses_program_structure() {
        let p = parse_source("Imports NVB.IO\nModule M\n Sub Main()\n  Print 1\n End Sub\nEnd Module\n").unwrap();
        assert_eq!(p.imports.len(), 1);
        assert!(matches!(p.body[0].kind, StmtKind::Module(_)));
    }

    #[test]
    fn operator_precedence() {
        let p = parse_source("Dim x = 1 + 2 * 3 ^ 2\n").unwrap();
        // 1 + (2 * (3 ^ 2))
        if let StmtKind::Dim(d) = &p.body[0].kind {
            if let ExprKind::Binary(BinOp::Add, _, r) = &d.init.as_ref().unwrap().kind {
                if let ExprKind::Binary(BinOp::Mul, _, r2) = &r.kind {
                    assert!(matches!(r2.kind, ExprKind::Binary(BinOp::Pow, _, _)));
                    return;
                }
            }
        }
        panic!("wrong tree shape");
    }

    #[test]
    fn reports_several_errors_at_once() {
        let errs = parse_source("Dim = 1\nPrint (\nDim y = 2 +\n").unwrap_err();
        assert!(errs.len() >= 2, "expected error recovery to report multiple errors, got {:?}", errs.len());
    }

    #[test]
    fn interpolation_is_parsed() {
        let p = parse_source("Dim s = $\"a {1 + 2} b {{x}}\"\n").unwrap();
        if let StmtKind::Dim(d) = &p.body[0].kind {
            if let ExprKind::Interp(parts) = &d.init.as_ref().unwrap().kind {
                assert_eq!(parts.len(), 3);
                return;
            }
        }
        panic!("not an interpolated string");
    }
}
