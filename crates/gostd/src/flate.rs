//! Port of Go 1.27's `compress/flate`.
//!
//! The writer makes the same bytes as Go's (amd64) for levels -2, 0, 5, 6
//! and 7 to 9; levels 1 to 4, which the program never asks for, are
//! refused. Decompression is miniz_oxide's; a stream it refuses goes
//! through a port of Go's decoder for Go's error.
mod deflate;
mod exact;
mod fast;
mod huffman;
mod inflate;
mod tables;
mod tokens;

pub(crate) use deflate::Compressor;
pub use deflate::{
    BEST_COMPRESSION, BEST_SPEED, DEFAULT_COMPRESSION, HUFFMAN_ONLY, NO_COMPRESSION, Writer,
    deflate,
};
pub use exact::Exact;
pub use inflate::{CorruptInputError, Decoder, Reader, inflate};

crate::sentinel! {
    /// Go's `io.EOF`.
    pub fn err_eof = "EOF"
}
crate::sentinel! {
    /// Go's `io.ErrUnexpectedEOF`.
    pub fn err_unexpected_eof = "unexpected EOF"
}

#[cfg(test)]
pub(crate) mod tests;
