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
}
impl<'a> std::ops::Index<SourceFileOffset> for ZeroPaddedBytesRef<'a> {
    type Output = u8;
    fn index(&self, index: SourceFileOffset) -> &u8 {
        return &self.0[index as usize];
    }
}

// TODO(strager): Only allow in testing.
pub fn parse_html(source: &[u8]) -> FormatResult {
    // TODO(strager): This is quite inefficient.
    let mut source: Vec<u8> = source.to_vec();
    for _ in 0..ZERO_PADDED_BYTES_PADDING_SIZE {
        source.push(0);
    }
    return parse_html_zpb(ZeroPaddedBytesRef::new_checked(&source[..]));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_p_tag() {
        let p: FormatResult = parse_html(b"<p ></p >");
        assert_eq!(
            p.ws_notes,
            vec![
                FormatWSNote {
                    // <p ></p >
                    // `
                    range: (0, 0),
                    kind: WSKind::IndentIfNewLine { level: 0 },
                },
                FormatWSNote {
                    // <p ></p >
                    //   ^
                    range: (2, 3),
                    kind: WSKind::NoWhitespace,
                },
                FormatWSNote {
                    // <p ></p >
                    //     `
                    range: (4, 4),
                    kind: WSKind::IndentIfNewLine { level: 1 },
                },
                FormatWSNote {
                    // <p ></p >
                    //     `
                    range: (4, 4),
                    kind: WSKind::IndentIfNewLine { level: 0 },
                },
                FormatWSNote {
                    // <p ></p >
                    //        ^
                    range: (7, 8),
                    kind: WSKind::NoWhitespace,
                },
            ]
        );
    }
}
