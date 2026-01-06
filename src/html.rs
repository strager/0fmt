use crate::core::*;
use crate::fmt::*;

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
                                    range: tag_start_offset..tag_start_offset,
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
                                range: tag_start_offset..tag_start_offset,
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
                                    range: self.source_offset..self.source_offset,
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
        return begin_offset..end_offset;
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
#[macro_export]
macro_rules! assert_parse_html {
    ($source: literal, snapshot!(@ $expected_snapshot: literal) $(,)?) => {
        {
            use $crate::core::{ZeroPaddedBytesBuffer, ZeroPaddedBytesRef};
            use $crate::html::parse_html_zpb;
            use $crate::test::{annotate_ws_notes, with_insta_parse_test_settings};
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
    #[test]
    fn parse_p_tag() {
        crate::assert_parse_html!(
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
}
