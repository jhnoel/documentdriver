use crate::*;
use gostd::json::ToJson;
use std::io::Write;

/// Streams JSON values to a writer one at a time, so a long list of values
/// needs no output buffer.
pub struct ObjectEncoder<'a> {
    w: &'a mut dyn Write,
}

impl<'a> ObjectEncoder<'a> {
    /// Returns an ObjectEncoder writing to w.
    pub fn new(w: &'a mut dyn Write) -> ObjectEncoder<'a> {
        ObjectEncoder { w }
    }

    /// Encodes v as JSON and writes it to the underlying writer.
    pub fn encode<T: ToJson + ?Sized>(&mut self, v: &T) -> gostd::Result<()> {
        let b = self.encode_buffered(v)?;
        self.write(&b)
    }

    /// Encodes v and returns its bytes, for the caller to write (trimmed,
    /// for a fragment of a larger value) with [`ObjectEncoder::write`].
    pub fn encode_buffered<T: ToJson + ?Sized>(&mut self, v: &T) -> gostd::Result<Vec<u8>> {
        marshal(v)
    }

    /// Writes b to the underlying writer verbatim.
    pub fn write(&mut self, b: &[u8]) -> gostd::Result<()> {
        Ok(self.w.write_all(b)?)
    }

    /// Writes s to the underlying writer verbatim, for the separators and
    /// punctuation between encoded values.
    pub fn write_string(&mut self, s: &str) -> gostd::Result<()> {
        self.write(s.as_bytes())
    }
}
