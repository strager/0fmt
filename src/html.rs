use std::fmt::Write;

pub struct FormatResult {
    ws_notes: Vec<FormatWSNote>,
}

pub type SourceFileOffset = usize;

/// (begin, end) range. begin is inclusive; end is exclusive.
pub type SourceFileRange = (SourceFileOffset, SourceFileOffset);

#[derive(Debug, Eq, PartialEq)]
pub struct FormatWSNote {
    range: SourceFileRange,
    kind: WSKind,
}

#[derive(Debug, Eq, PartialEq)]
pub enum WSKind {
    NoWhitespace,
    IndentIfNewLine { level: u64 },
}

pub const ZERO_PADDED_BYTES_PADDING_SIZE: usize = 1;
/// Invariant: self.0[(self.0.len() - ZERO_PADDED_BYTES_PADDING_SIZE)..].iter().all(|x: &u8| *x == 0)
#[derive(Clone, Copy)]
pub struct ZeroPaddedBytesRef<'a>(&'a [u8]);
impl<'a> ZeroPaddedBytesRef<'a> {
    fn new_checked(bytes: &'a [u8]) -> ZeroPaddedBytesRef<'a> {
        if bytes.len() < ZERO_PADDED_BYTES_PADDING_SIZE
            || !(bytes[(bytes.len() - ZERO_PADDED_BYTES_PADDING_SIZE)..]
                .iter()
                .all(|x: &u8| *x == 0))
        {
            panic!(
                "ZeroPaddedBytesRef::new_checked given bytes without expected {ZERO_PADDED_BYTES_PADDING_SIZE} trailing zero bytes"
            );
        }
        return ZeroPaddedBytesRef(bytes);
    }

    fn len(&self) -> SourceFileOffset {
        return self.0.len() - ZERO_PADDED_BYTES_PADDING_SIZE;
    }

    fn bytes(&self) -> &[u8] {
        return &self.0[..self.len()];
    }
}
impl<'a> std::ops::Index<SourceFileOffset> for ZeroPaddedBytesRef<'a> {
    type Output = u8;
    fn index(&self, index: SourceFileOffset) -> &u8 {
        return &self.0[index as usize];
    }
}
impl std::fmt::Display for ZeroPaddedBytesRef<'_> {
    /// Display bytes as UTF-8, writing invalid sequences as "[byte XX]".
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for utf8_chunk in self.bytes().utf8_chunks() {
            f.write_str(utf8_chunk.valid())?;
            for byte in utf8_chunk.invalid() {
                write!(f, "[byte {:02x}]", byte)?;
            }
        }
        return Ok(());
    }
}
impl serde::Serialize for ZeroPaddedBytesRef<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match std::str::from_utf8(self.bytes()) {
            Ok(s) => {
                // Common case. Avoid copying self.bytes().
                return serializer.serialize_str(s);
            }
            Err(_) => {
                // Format using std::fmt::Display.
                return serializer.collect_str(self);
            }
        }
    }
}

/// Like ZeroPaddedBytesRef but owning. Used for testing.
pub struct ZeroPaddedBytesBuffer(Vec<u8>);

impl ZeroPaddedBytesBuffer {
    pub fn from_slice(source: &[u8]) -> ZeroPaddedBytesBuffer {
        let mut vec: Vec<u8> = source.to_vec();
        for _ in 0..ZERO_PADDED_BYTES_PADDING_SIZE {
            vec.push(0);
        }
        return ZeroPaddedBytesBuffer(vec);
    }

    pub fn as_ref(&self) -> ZeroPaddedBytesRef<'_> {
        return ZeroPaddedBytesRef::new_checked(&self.0);
    }
}

// TODO(strager): Only allow in testing.
pub fn parse_html(source: &[u8]) -> FormatResult {
    let source = ZeroPaddedBytesBuffer::from_slice(source);
    return parse_html_zpb(source.as_ref());
}

pub fn parse_html_zpb<'a>(source: ZeroPaddedBytesRef<'a>) -> FormatResult {
    let mut p: HTMLParser = HTMLParser {
        source: source,
        source_offset: 0,
        ws_notes: vec![],
        state: HTMLParserState::Data,
        element_level: 0,
        is_close_tag: None,
        tag_start_offset: None,
    };
    p.parse();
    return FormatResult {
        ws_notes: p.ws_notes,
    };
}

struct HTMLParser<'a> {
    source: ZeroPaddedBytesRef<'a>,
    source_offset: SourceFileOffset,
    ws_notes: Vec<FormatWSNote>,
    state: HTMLParserState,
    element_level: u64,
    is_close_tag: Option<bool>,
    tag_start_offset: Option<SourceFileOffset>,
}

/// Modeled after <https://html.spec.whatwg.org/multipage/parsing.html#tokenization>.
enum HTMLParserState {
    /// <https://html.spec.whatwg.org/multipage/parsing.html#data-state>
    Data,
    /// <https://html.spec.whatwg.org/multipage/parsing.html#tag-open-state>
    TagOpen,
    /// <https://html.spec.whatwg.org/multipage/parsing.html#end-tag-open-state>
    EndTagOpen,
    /// <https://html.spec.whatwg.org/multipage/parsing.html#before-attribute-name-state>
    BeforeAttributeName,
}

impl<'a> HTMLParser<'a> {
    fn parse(&mut self) {
        loop {
            match self.state {
                // <https://html.spec.whatwg.org/multipage/parsing.html#data-state>
                HTMLParserState::Data => match self.source[self.source_offset] {
                    b'<' => {
                        self.tag_start_offset = Some(self.source_offset);
                        self.source_offset += 1;
                        self.state = HTMLParserState::TagOpen;
                        self.is_close_tag = None;
                    }
                    0 => {
                        let eof: bool = self.source_offset == self.source.len();
                        if eof {
                            return;
                        } else {
                            unimplemented!();
                        }
                    }
                    _ => {
                        unimplemented!();
                    }
                },

                // https://html.spec.whatwg.org/multipage/parsing.html#tag-open-state
                HTMLParserState::TagOpen => {
                    match self.source[self.source_offset] {
                        b'A'..=b'Z' | b'a'..=b'z' => {
                            // Have: <br>
                            //        ^
                            self.is_close_tag = Some(false);
                            if let Some(tag_start_offset) = self.tag_start_offset {
                                self.ws_notes.push(FormatWSNote {
                                    range: (tag_start_offset, tag_start_offset),
                                    kind: WSKind::IndentIfNewLine {
                                        level: self.element_level,
                                    },
                                });
                            }
                            self.state = self.parse_tag_name();
                        }
                        b'/' => {
                            // Have: </br>
                            //        ^
                            self.source_offset += 1;
                            self.state = HTMLParserState::EndTagOpen;
                            self.is_close_tag = Some(true);
                        }
                        _ => {
                            unimplemented!();
                        }
                    }
                }

                // <https://html.spec.whatwg.org/multipage/parsing.html#end-tag-open-state>
                HTMLParserState::EndTagOpen => match self.source[self.source_offset] {
                    b'A'..=b'Z' | b'a'..=b'z' => {
                        self.state = self.parse_tag_name();
                        if let Some(tag_start_offset) = self.tag_start_offset {
                            self.ws_notes.push(FormatWSNote {
                                range: (tag_start_offset, tag_start_offset),
                                kind: WSKind::IndentIfNewLine {
                                    level: self.element_level - 1,
                                },
                            });
                        }
                    }
                    _ => {
                        unimplemented!();
                    }
                },

                // <https://html.spec.whatwg.org/multipage/parsing.html#before-attribute-name-state>
                HTMLParserState::BeforeAttributeName => {
                    match self.source[self.source_offset] {
                        b' ' => {
                            let ws_range: SourceFileRange = self.skip_ws();
                            // FIXME(strager): If an attribute follows, NoWhitespace is wrong.
                            self.ws_notes.push(FormatWSNote {
                                range: ws_range,
                                kind: WSKind::NoWhitespace,
                            });
                        }
                        b'>' => {
                            // Have: <br>
                            //          ^
                            self.source_offset += 1;
                            self.state = HTMLParserState::Data;
                            // TODO(strager): For autoclosing elements, do not += 1.
                            self.element_level += 1;
                            if self.is_close_tag == Some(false) {
                                self.ws_notes.push(FormatWSNote {
                                    range: (self.source_offset, self.source_offset),
                                    kind: WSKind::IndentIfNewLine {
                                        level: self.element_level,
                                    },
                                });
                            }
                        }
                        _ => {
                            unimplemented!();
                        }
                    }
                }
            }
        }
    }

    /// <https://html.spec.whatwg.org/multipage/parsing.html#tag-name-state>
    ///
    /// After consuming the tag name, consumes the character after (if
    /// appropriate) and returns the next state.
    fn parse_tag_name(&mut self) -> HTMLParserState {
        self.source_offset += 1;
        match self.source[self.source_offset] {
            b' ' => {
                return HTMLParserState::BeforeAttributeName;
            }
            _ => {
                unimplemented!();
            }
        }
    }

    fn skip_ws(&mut self) -> SourceFileRange {
        let begin_offset: SourceFileOffset = self.source_offset;
        loop {
            match self.source[self.source_offset] {
                b' ' => {
                    self.source_offset += 1;
                }
                _ => {
                    break;
                }
            }
        }
        let end_offset: SourceFileOffset = self.source_offset;
        return (begin_offset, end_offset);
    }
}

/// Runs parse_html($source) then compares its result to $expected_snapshot.
///
/// $source must be a &[u8].
///
/// $expected_snapshot is managed by 'cargo insta'. $expected_snapshot must be a
/// string literal prefixed with '@' so it is found by the 'cargo insta' tool.
/// The snapshot!() call is mandatory to improve code formatting, but there is
/// actually no macro called "snapshot".
///
/// Example:
/// ```rust
/// assert_parse_html!(b"<p ></p >", snapshot!(@r###"
///   <p ></p >
///          ^ NoWS
///       ` Indent 0
///       ` Indent 1
///     ^ NoWS
///   ` Indent 0
/// "###));
/// ```
macro_rules! assert_parse_html {
    ($source: literal, snapshot!(@ $expected_snapshot: literal) $(,)?) => {
        {
            // TODO(strager): Use concat_bytes!() instead (if it compiles quickly).
            let source_buf: ZeroPaddedBytesBuffer = ZeroPaddedBytesBuffer::from_slice($source);
            let source_zpb: ZeroPaddedBytesRef = source_buf.as_ref();
            with_insta_parse_test_settings(source_zpb, &|| {
                insta::assert_snapshot!(annotate_ws_notes(source_zpb, &parse_html_zpb(source_zpb).ws_notes), @ $expected_snapshot);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_p_tag() {
        assert_parse_html!(
            b"<p ></p  >",
            snapshot!(@r###"
            <p ></p  >
                   ^^ NoWS
                ` Indent 0
                ` Indent 1
              ^ NoWS
            ` Indent 0
            "###),
        );
    }

    #[test]
    fn serialize_zero_padded_bytes_ref_with_valid_utf8() {
        serde_test::assert_ser_tokens(
            &ZeroPaddedBytesRef::new_checked(b"hello world\0"),
            &[serde_test::Token::Str("hello world")],
        );
    }

    #[test]
    fn serialize_zero_padded_bytes_ref_with_invalid_utf8() {
        serde_test::assert_ser_tokens(
            &ZeroPaddedBytesRef::new_checked(b"hello\xff\xfeworld\0"),
            &[serde_test::Token::Str("hello[byte ff][byte fe]world")],
        );
    }

    /// Improves Insta output by applying settings. Calls insta::Settings::bind() with f.
    ///
    /// This function exists to reduce code generation bloat in macros.
    fn with_insta_parse_test_settings(source: ZeroPaddedBytesRef, f: &dyn Fn()) {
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
    fn annotate_ws_notes(input: ZeroPaddedBytesRef, notes: &[FormatWSNote]) -> String {
        let mut result: String = String::new();
        write!(result, "{}", input).expect("String appending should not fail");
        for note/*: &FormatWSNote*/ in notes.iter().rev() {
            result.push('\n');
            let (start, end): (SourceFileOffset, SourceFileOffset) = note.range;
            for _ in 0..start {
                result.push(' ');
            }
            if start == end {
                result.push('`');
            } else {
                for _ in start..end {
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
}
