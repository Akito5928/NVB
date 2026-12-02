#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Span {
    pub line: u32,
    pub col: u32,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
    pub span: Span,
    pub hint: Option<String>,
}

impl Diagnostic {
    pub fn error(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Diagnostic { severity: Severity::Error, code, message: message.into(), span, hint: None }
    }
    pub fn warning(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Diagnostic { severity: Severity::Warning, code, message: message.into(), span, hint: None }
    }
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// Render: file, line, column, code, message, source excerpt and hint.
    pub fn render(&self, file: &str, src: &str) -> String {
        let label = if self.is_error() { "error" } else { "warning" };
        let mut s = format!("{}[{}]: {}\n", label, self.code, self.message);
        let line = self.span.line.max(1) as usize;
        let col = self.span.col.max(1) as usize;
        let num = line.to_string();
        let pad = " ".repeat(num.len());
        s.push_str(&format!("{}--> {}:{}:{}\n", pad, file, line, col));
        if let Some(text) = src.lines().nth(line - 1) {
            s.push_str(&format!("{} |\n{} | {}\n{} | {}^\n", pad, num, text, pad, " ".repeat(col - 1)));
        }
        if let Some(h) = &self.hint {
            s.push_str(&format!("{} = hint: {}\n", pad, h));
        }
        s
    }
}
