use gostd::time::{self, Time};
use gostd::zip::{DEFLATE, FileHeader, Writer};
use gostd::{Error, Result};
use std::io::Write;

/// ZipStamp is the modification time of every member BuildZip writes:
/// 1980-01-01, the zip format's earliest, so a built package is the same
/// bytes every time.
pub fn zip_stamp() -> Time {
    time::date(1980, 1, 1, 0, 0, 0, 0)
}

/// ZipMember is one member of a zip BuildZip writes: its name in the zip
/// (no leading slash) and its content, text unless a caller names bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ZipMember<B = String> {
    pub name: String,
    pub body: B,
}

/// BuildZip returns the bytes of a new zip holding members in order, each
/// deflated and stamped ZipStamp: a template package or a test fixture.
/// It is the one zip writer outside the package's own Save (archtest
/// TestZipThroughOPC).
pub fn build_zip<B: AsRef<[u8]>>(members: &[ZipMember<B>]) -> Result<Vec<u8>> {
    let mut zw = Writer::new(Vec::new());
    let modified = Some(zip_stamp().unix());
    for m in members {
        zw.create_header(FileHeader { name: m.name.as_bytes().to_vec(), method: DEFLATE, modified, ..Default::default() })
            .and_then(|()| zw.write_all(m.body.as_ref()).map_err(Error::from))
            .map_err(|e| gostd::errorf!(wrap e; "opc: zip member {}: {e}", m.name))?;
    }
    zw.close().map_err(|e| gostd::errorf!(wrap e; "opc: finish zip: {e}"))?;
    Ok(zw.into_inner())
}
