//! Package opc reads and writes the OPC zip package. Members are read lazily,
//! untouched members are copied with zip.Writer.Copy so their compressed bytes
//! survive, a save goes to a temporary file that is renamed over the original,
//! and a no-op save writes nothing.
#![forbid(unsafe_code)]

mod contenttypes;
mod dangling;
mod explain;
mod fault;
mod limits;
mod mainpart;
mod package;
mod reach;
mod rels;
mod save;
mod seal;
mod stored;
mod zip;

pub use contenttypes::*;
pub use explain::*;
pub use fault::*;
pub use limits::*;
pub use mainpart::*;
pub use package::*;
pub use rels::*;
pub use save::*;
pub use seal::*;
pub use zip::*;

#[cfg(test)]
mod contenttypes_test;
#[cfg(test)]
mod dangling_test;
#[cfg(test)]
mod explain_test;
#[cfg(test)]
mod fault_test;
#[cfg(test)]
mod fuzz_test;
#[cfg(test)]
mod lenient_test;
#[cfg(test)]
mod limits_test;
#[cfg(test)]
mod opc_test;
#[cfg(test)]
mod patch_test;
#[cfg(test)]
mod recognise_test;
#[cfg(test)]
mod rels_test;
#[cfg(test)]
mod save_limits_test;
#[cfg(test)]
mod stored_test;
#[cfg(test)]
mod testdeck_test;
#[cfg(test)]
mod utf16_test;
#[cfg(test)]
mod util_test;
#[cfg(test)]
mod zip_test;
