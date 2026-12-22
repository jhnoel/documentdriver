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
/// (no leading slash) and its content.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ZipMember {
    pub name: String,
    pub body: String,
}

/// BuildZip returns the bytes of a new zip holding members in order, each
/// deflated and stamped ZipStamp: a template package or a test fixture.
/// It is the one zip writer outside the package's own Save (archtest
/// TestZipThroughOPC).
pub fn build_zip(members: &[ZipMember]) -> Result<Vec<u8>> {
    build_zip_of(members.iter().map(|m| (&*m.name, m.body.as_bytes())))
}

/// build_zip_of is build_zip for members that need not be text: (name,
/// content).
pub fn build_zip_of<'a>(members: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Result<Vec<u8>> {
    let mut zw = Writer::new(Vec::new());
    let modified = Some(zip_stamp().unix());
    for (name, body) in members {
        zw.create_header(FileHeader {
            name: name.as_bytes().to_vec(),
            method: DEFLATE,
            modified,
            ..Default::default()
        })
        .and_then(|()| zw.write_all(body).map_err(Error::from))
        .map_err(|e| gostd::errorf!(wrap e; "opc: zip member {name}: {e}"))?;
    }
    zw.close()
        .map_err(|e| gostd::errorf!(wrap e; "opc: finish zip: {e}"))?;
    Ok(zw.into_inner())
}
