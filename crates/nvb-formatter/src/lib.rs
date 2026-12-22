//! NVB source formatter (`nvb fmt`): normalises indentation, trailing whitespace and blank lines.
//! Token spelling, comments and line breaks are preserved.

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Block,
    Select,
    Interface,
}

fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    for (i, ch) in line.char_indices() {
        match ch {
            '"' => in_str = !in_str,
            '\'' if !in_str => return &line[..i],
            _ => {}
        }
    }
    line
}

fn words(code: &str) -> Vec<String> {
    code.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect()
}

/// `... = Function(x As Integer)` / `Sub()` at the end of a line opens a multi-line lambda body.
fn is_lambda_header(code: &str) -> bool {
    let lc = code.to_lowercase();
    for pat in ["function(", "sub("] {
        let Some(i) = lc.rfind(pat) else { continue };
        if i > 0 {
            let prev = lc[..i].chars().next_back().unwrap();
            if prev.is_alphanumeric() || prev == '_' {
                continue;
            }
        } else {
            continue;
        }
        let open = i + pat.len() - 1;
        let mut depth = 0;
        let mut close = None;
        for (k, ch) in lc[open..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + k);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(j) = close else { continue };
        let rest = lc[j + 1..].trim();
        if rest.is_empty() || (rest.starts_with("as ") && rest[3..].split_whitespace().count() == 1) {
            return true;
        }
    }
    false
}

pub fn format_source(src: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut stack: Vec<(Kind, usize)> = Vec::new();
    let mut prev_continues = false;
    let mut blank_run = 0;
    for raw in src.lines() {
        let t = raw.trim();
        if t.is_empty() {
            blank_run += 1;
            if blank_run == 1 && !out.is_empty() {
                out.push(String::new());
            }
            prev_continues = false;
            continue;
        }
        blank_run = 0;
        let body_level = match stack.last() {
            None => 0,
            Some((Kind::Select, l)) => l + 2,
            Some((Kind::Block, l)) | Some((Kind::Interface, l)) => l + 1,
        };
        let code = strip_comment(t).trim_end();
        if prev_continues {
            out.push(format!("{}{}", "    ".repeat(body_level + 1), t));
            prev_continues = code.ends_with(" _");
            continue;
        }
        prev_continues = code.ends_with(" _");
        let ws = words(code);
        let mut idx = 0;
        while idx < ws.len() && matches!(ws[idx].as_str(), "public" | "private" | "friend" | "protected" | "shared" | "overridable" | "overrides" | "mustoverride" | "mustinherit" | "async") {
            idx += 1;
        }
        let w1 = ws.get(idx).map(|s| s.as_str()).unwrap_or("");
        let level;
        match w1 {
            "end" | "next" | "loop" if idx == 0 => {
                let (_, l) = stack.pop().unwrap_or((Kind::Block, 0));
                level = l;
            }
            "else" | "elseif" | "catch" | "finally" if idx == 0 => {
                level = stack.last().map(|(_, l)| *l).unwrap_or(0);
            }
            "case" if idx == 0 && matches!(stack.last(), Some((Kind::Select, _))) => {
                level = stack.last().map(|(_, l)| l + 1).unwrap_or(0);
            }
            _ => {
                level = body_level;
                let lc = code.to_lowercase();
                let in_iface = matches!(stack.last(), Some((Kind::Interface, _)));
                let bodyless = ws.iter().any(|w| w == "mustoverride");
                let opens = match w1 {
                    "sub" | "function" if in_iface || bodyless => false,
                    "sub" | "function" | "module" | "namespace" | "class" | "interface" | "while" | "for" | "do" | "try" | "select" | "using" | "enum" => true,
                    _ if is_lambda_header(code) => true,
                    "if" => lc.trim_end().ends_with("then") && lc.trim_end().len() > 4 && {
                        let b = lc.trim_end().as_bytes();
                        let n = b.len();
                        n < 5 || !(b[n - 5].is_ascii_alphanumeric() || b[n - 5] == b'_')
                    },
                    _ => false,
                };
                // single-line `Sub`/`Function` stubs are not supported by the language, so any opener opens a block
                if opens {
                    let kind = match w1 {
                        "select" => Kind::Select,
                        "interface" => Kind::Interface,
                        _ => Kind::Block,
                    };
                    stack.push((kind, level));
                }
            }
        }
        out.push(format!("{}{}", "    ".repeat(level), t));
    }
    while out.last().map_or(false, |l| l.is_empty()) {
        out.pop();
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indents_blocks() {
        let src = "Module M\nSub Main()\nIf x Then\nPrint 1\nElse\nPrint 2\nEnd If\nEnd Sub\nEnd Module\n";
        let want = "Module M\n    Sub Main()\n        If x Then\n            Print 1\n        Else\n            Print 2\n        End If\n    End Sub\nEnd Module\n";
        assert_eq!(format_source(src), want);
    }

    #[test]
    fn select_case_levels() {
        let src = "Select Case a\nCase 1\nPrint 1\nCase Else\nPrint 2\nEnd Select\n";
        let want = "Select Case a\n    Case 1\n        Print 1\n    Case Else\n        Print 2\nEnd Select\n";
        assert_eq!(format_source(src), want);
    }

    #[test]
    fn single_line_if_is_not_a_block() {
        let src = "If x Then Print 1\nPrint 2\n";
        assert_eq!(format_source(src), src);
    }

    #[test]
    fn interface_members_do_not_open_blocks() {
        let src = "Interface I\nSub Go()\nFunction F() As Integer\nEnd Interface\nClass C\nPublic MustOverride Sub X()\nPublic Sub Y()\nEnd Sub\nEnd Class\n";
        let want = "Interface I\n    Sub Go()\n    Function F() As Integer\nEnd Interface\nClass C\n    Public MustOverride Sub X()\n    Public Sub Y()\n    End Sub\nEnd Class\n";
        assert_eq!(format_source(src), want);
    }

    #[test]
    fn multiline_lambda_bodies_are_indented() {
        let src = "Dim f = Function(x As Integer)\nReturn x\nEnd Function\nPrint 1\n";
        assert_eq!(format_source(src), "Dim f = Function(x As Integer)\n    Return x\nEnd Function\nPrint 1\n");
        let one = "Dim g = Function(x) x * 2\nPrint 2\n";
        assert_eq!(format_source(one), one);
    }

    #[test]
    fn idempotent() {
        let src = "For i = 1 To 3\n  Print i ' c\nNext\n\n\n\nPrint 9\n";
        let once = format_source(src);
        assert_eq!(format_source(&once), once);
    }
}
