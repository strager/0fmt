pub type SourceFileOffset = usize;

/// (begin, end) range. begin is inclusive; end is exclusive.
pub type SourceFileRange = std::ops::Range<SourceFileOffset>;

pub const ZERO_PADDED_BYTES_PADDING_SIZE: usize = 1;
/// Invariant: self.0[(self.0.len() - ZERO_PADDED_BYTES_PADDING_SIZE)..].iter().all(|x: &u8| *x == 0)
#[derive(Clone, Copy)]
pub struct ZeroPaddedBytesRef<'a>(&'a [u8]);
impl<'a> ZeroPaddedBytesRef<'a> {
    pub fn new_checked(bytes: &'a [u8]) -> ZeroPaddedBytesRef<'a> {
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

    pub fn len(&self) -> SourceFileOffset {
        return self.0.len() - ZERO_PADDED_BYTES_PADDING_SIZE;
    }

    pub fn bytes(&self) -> &[u8] {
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
#[cfg(test)]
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

#[cfg(test)]
mod test {
    use super::*;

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
}
