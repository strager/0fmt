use crate::core::SourceFileRange;

pub struct FormatResult {
    pub ws_notes: Vec<FormatWSNote>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct FormatWSNote {
    pub range: SourceFileRange,
    pub kind: WSKind,
}

#[derive(Debug, Eq, PartialEq)]
pub enum WSKind {
    NoWhitespace,
    IndentIfNewLine { level: u64 },
}
