use std::fmt::Write;

use crate::core::*;
use crate::fmt::*;

/// Improves Insta output by applying settings. Calls insta::Settings::bind() with f.
///
/// This function exists to reduce code generation bloat in macros.
pub fn with_insta_parse_test_settings(source: ZeroPaddedBytesRef, f: &dyn Fn()) {
    let mut insta_settings: insta::Settings = insta::Settings::clone_current();
    insta_settings.set_omit_expression(true);
    insta_settings.set_info(&SourceSnapshotInfo { source });
    insta_settings.bind(|| {
        f();
    });
}

/// Used with insta::Settings::set_info() to improve Insta output.
#[derive(serde::Serialize)]
struct SourceSnapshotInfo<'a> {
    source: ZeroPaddedBytesRef<'a>,
}

/// Pretty-print notes below input using ASCII art markers.
///
/// Example output:
/// ```
/// <p ></p   >
///        ^^^ NoWS
///     ` Indent 0
///     ` Indent 1
///   ^ NoWS
/// ` Indent 0
/// ```
///
/// Notes are printed in reverse order.
pub fn annotate_ws_notes(input: ZeroPaddedBytesRef, notes: &[FormatWSNote]) -> String {
    let mut result: String = String::new();
    write!(result, "{}", input).expect("String appending should not fail");
    for note/*: &FormatWSNote*/ in notes.iter().rev() {
        result.push('\n');
        for _ in 0..note.range.start {
            result.push(' ');
        }
        if note.range.start == note.range.end {
            result.push('`');
        } else {
            for _ in note.range.start..note.range.end {
                result.push('^');
            }
        }
        result.push(' ');
        match note.kind {
            WSKind::NoWhitespace => result.push_str("NoWS"),
            WSKind::IndentIfNewLine { level } => {
                result.push_str("Indent ");
                result.push_str(&level.to_string());
            }
        }
    }
    return result;
}
