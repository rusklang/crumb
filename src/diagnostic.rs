use crate::syntax::{self, Location};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DiagnosticKind {
    Syntax,
    Validation,
    Backend,
}

#[derive(Debug)]
pub struct Diagnostic {
    pub kind: DiagnosticKind,
    pub offset: usize,
    pub message: String,
    pub loc: Option<Location>,
}
impl Diagnostic {
    pub(crate) fn new(offset: usize, msg: impl Into<String>) -> Self {
        Self {
            kind: DiagnosticKind::Validation,
            offset,
            message: msg.into(),
            loc: None,
        }
    }
    pub(crate) fn at(i: &syntax::Inst, msg: impl Into<String>) -> Self {
        Self {
            kind: DiagnosticKind::Validation,
            offset: i.offset,
            message: msg.into(),
            loc: i.loc.clone(),
        }
    }
    pub(crate) fn syntax(offset: usize, msg: impl Into<String>) -> Self {
        Self {
            kind: DiagnosticKind::Syntax,
            ..Self::new(offset, msg)
        }
    }
    pub fn render(&self, src: &str) -> String {
        let prefix = &src[..self.offset];
        let line = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
        let col = self.offset + 1 - prefix.rfind('\n').map_or(0, |i| i + 1);
        let mut msg = format!("{line}:{col}: error: {}", self.message);
        if let Some(l) = &self.loc {
            msg.push_str(&format!(
                "\n{}:{}:{}: note: source location",
                l.file, l.line, l.column
            ))
        }
        msg
    }
}
