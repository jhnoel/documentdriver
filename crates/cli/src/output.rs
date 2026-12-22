use crate::*;
use std::io::{self, Write};

/// The base of a document: "sha256:" and the hex SHA-256 of its bytes.
pub fn hash(data: &[u8]) -> String {
    format!(
        "sha256:{}",
        gostd::hex::encode_to_string(&gostd::hash::sha256(data))
    )
}

/// Writes one JSON document and a newline. b is the format's compact
/// layout; pretty re-indents it.
pub fn write_json(w: &mut dyn Write, b: &[u8], pretty: bool) -> gostd::Result<()> {
    let end = b.iter().rposition(|c| *c != b'\n').map_or(0, |i| i + 1);
    let mut b = if pretty {
        gostd::json::indent(&b[..end], "", "  ")?
    } else {
        b[..end].to_vec()
    };
    b.push(b'\n');
    w.write_all(&b)
        .map_err(|e| err!(CODE_IO, "", "write the result: {}", write_fault(e)).into())
}

/// The error a writer returned: one that carries a `cli::Error`
/// (ResultWriter's) is worded as it is.
fn write_fault(e: io::Error) -> String {
    match e.get_ref() {
        Some(inner) => inner.to_string(),
        None => gostd::errors::io_text(&e),
    }
}

impl Parsed {
    /// Returns the writer a command writes its JSON result to: it adds
    /// "format", the format the command ran as, as the object's first key,
    /// in the layout --pretty asks for, and passes the rest on as it comes.
    /// A result always has keys of its own (base).
    pub fn result<'a>(&self, w: &'a mut dyn Write) -> ResultWriter<'a> {
        let open = if self.has("pretty") {
            format!("{{\n  \"format\": \"{}\",", self.format)
        } else {
            format!("{{\"format\":\"{}\",", self.format)
        };
        ResultWriter {
            w,
            open,
            done: false,
        }
    }

    /// Writes b, a command's JSON result, as write_json does, with its
    /// format first (result).
    pub fn write_result(&self, w: &mut dyn Write, b: &[u8]) -> gostd::Result<()> {
        write_json(&mut self.result(w), b, self.has("pretty"))
    }
}

/// Replaces the opening brace of the JSON object written through it with
/// open.
pub struct ResultWriter<'a> {
    w: &'a mut dyn Write,
    open: String,
    done: bool,
}

impl Write for ResultWriter<'_> {
    /// Passes b on, the first brace replaced.
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.done || b.is_empty() {
            return self.w.write(b);
        }
        if b[0] != b'{' {
            return Err(io::Error::other(
                err!(CODE_INTERNAL, "", "the result is not a JSON object").to_string(),
            ));
        }
        self.done = true;
        self.w.write_all(self.open.as_bytes())?;
        self.w.write_all(&b[1..])?;
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.w.flush()
    }
}
