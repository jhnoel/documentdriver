use crate::*;
use gostd::flate::{Decoder, err_eof};
use gostd::zip;
use std::borrow::Cow;
use std::cell::{Ref, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// entry is one zip entry; a directory entry has no data.
#[derive(Clone, Debug, Default)]
pub(crate) struct Entry {
    pub(crate) name: String,
    crc: u32,
    data: RefCell<Cow<'static, [u8]>>,
}

impl Entry {
    /// new is the entry called name with content data, whose CRC-32 is crc.
    pub(crate) fn new(name: String, data: Vec<u8>, crc: u32) -> Entry {
        Entry {
            name,
            crc,
            data: RefCell::new(Cow::Owned(data)),
        }
    }

    /// data is the content of the entry.
    pub(crate) fn data(&self) -> Ref<'_, [u8]> {
        Ref::map(self.data.borrow(), |d| &**d)
    }

    /// kept is the content, kept for the life of the process: the view of a
    /// parsed part refers into it.
    pub(crate) fn kept(&self) -> &'static [u8] {
        let kept: &'static [u8] = match self.data.take() {
            Cow::Borrowed(b) => b,
            Cow::Owned(b) => match String::from_utf8(b) {
                Ok(s) => opc::keep_text(s, self.crc).as_bytes(),
                Err(err) => Box::leak(err.into_bytes().into_boxed_slice()),
            },
        };
        self.data.replace(Cow::Borrowed(kept));
        kept
    }
}

/// archive is a package read once: its entries, whether it is a readable
/// zip at all, and the container faults reading it found, in order.
#[derive(Clone, Debug, Default)]
pub(crate) struct Archive {
    pub(crate) entries: Vec<Entry>,
    pub(crate) ok: bool,
    pub(crate) faults: Vec<Finding>,
}

/// unzip reads a package's entries within the limits (readEntries), for
/// every check of it to share.
pub(crate) fn unzip(data: &[u8], l: opc::Limits) -> Rc<Archive> {
    let f = Findings::default();
    let entries = read_entries(data, l, &f);
    Rc::new(Archive {
        ok: entries.is_some(),
        entries: entries.unwrap_or_default(),
        faults: f.instances().into_iter().map(|inst| inst.finding).collect(),
    })
}

gostd::sentinel! {
    /// errLimit marks an entry whose reading exceeded a limit.
    pub(crate) fn err_limit = "exceeds a safety limit"
}

/// readEntries reads every zip entry within the limits. Container faults
/// are findings, not errors; it returns None when the bytes are not a
/// readable zip archive at all.
pub(crate) fn read_entries(data: &[u8], l: opc::Limits, findings: &Findings) -> Option<Vec<Entry>> {
    let Ok(zr) = zip::Reader::new(Rc::new(data.to_vec())) else {
        findings.add("", "package: not a readable zip archive", &[]);
        return None;
    };
    if zr.file.len() as i64 > l.max_entries {
        findings.add(
            "",
            "package: exceeds a safety limit (too many entries)",
            &[],
        );
        return None;
    }
    let mut r = Reader {
        limits: l,
        used: 0,
        decoder: None,
    };
    let mut entries = Vec::with_capacity(zr.file.len());
    for f in &zr.file {
        let name = entry_name(f);
        if f.flags & 0x1 != 0 {
            findings.add(&name, "package: entry is encrypted", &[]);
            continue;
        }
        if f.method != zip::STORE && f.method != zip::DEFLATE {
            // docxdriver meant to report this, but its zip reader (deflate
            // only) refused such entries first, so it reported "entry
            // cannot be read".
            findings.add(&name, "package: entry is neither stored nor deflated", &[]);
            continue;
        }
        let data = if name.ends_with('/') {
            f.data_offset().map(|_| Vec::new())
        } else {
            r.read(f)
        };
        match data {
            Ok(data) => entries.push(Entry::new(name, data, f.crc32)),
            Err(e) if e.is(&err_limit()) => {
                findings.add(&name, "package: entry exceeds a safety limit", &[])
            }
            Err(_) => findings.add(&name, "package: entry cannot be read", &[]),
        }
    }
    Some(entries)
}

/// entryName decodes an entry name as docxdriver's zip reader does: UTF-8
/// when the entry says so (or the name is ASCII), code page 437 otherwise.
pub(crate) fn entry_name(f: &zip::FileHeader) -> String {
    const UTF8_FLAG: u16 = 0x800;
    if f.flags & UTF8_FLAG != 0 || f.name.is_ascii() {
        return gostd::strings::to_valid_utf8(&f.name, "\u{fffd}");
    }
    f.name
        .iter()
        .map(|&c| {
            if c < 0x80 {
                char::from(c)
            } else {
                CP437[usize::from(c - 0x80)]
            }
        })
        .collect()
}

/// cp437 maps bytes 0x80-0xFF of code page 437 to Unicode.
pub(crate) static CP437: LazyLock<[char; 128]> = LazyLock::new(|| {
    let mut table = ['\u{fffd}'; 128];
    let text = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";
    for (to, c) in table.iter_mut().zip(text.chars()) {
        *to = c;
    }
    table
});

/// reader decompresses entries within the limits, counting the bytes
/// actually produced and consumed (never the sizes headers declare). It
/// keeps one decompressor, reset for each entry.
pub(crate) struct Reader {
    pub(crate) limits: opc::Limits,
    pub(crate) used: i64,
    pub(crate) decoder: Option<Decoder>,
}

/// initialCap bounds the buffer allocated up front from an entry's declared
/// size, which is attacker data.
pub(crate) const INITIAL_CAP: u64 = 1 << 20;

impl Reader {
    /// read decompresses and returns zip entry f within the limits.
    pub(crate) fn read(&mut self, f: &zip::File) -> std::result::Result<Vec<u8>, gostd::Error> {
        let raw = f.open_raw()?;
        let mut out = Vec::with_capacity(f.uncompressed_size64.min(INITIAL_CAP) as usize);
        if f.method == zip::DEFLATE {
            let mut d = self.decoder.take().unwrap_or_default();
            d.reset();
            loop {
                let (portion, err) = d.next_portion(&raw, usize::MAX);
                out.extend_from_slice(portion);
                self.count(portion.len(), out.len(), d.consumed())?;
                match err {
                    Some(e) if e.same(&err_eof()) => break,
                    Some(e) => {
                        self.decoder = Some(d);
                        return Err(e);
                    }
                    None => {}
                }
            }
            self.decoder = Some(d);
        } else {
            for portion in raw.chunks(INITIAL_CAP as usize) {
                out.extend_from_slice(portion);
                self.count(portion.len(), out.len(), out.len())?;
            }
        }
        // docxdriver's reader checked the CRC only; an entry shorter or longer
        // than its header declares is corrupt too.
        if out.len() as u64 != f.uncompressed_size64 || gostd::hash::crc32(&out) != f.crc32 {
            return Err(zip::err_checksum());
        }
        // The entries are kept for the whole check, at their exact size
        // (without the buffer's growth slack).
        out.shrink_to_fit();
        Ok(out)
    }

    /// count adds k bytes to those produced and applies the limits to an
    /// entry with n bytes so far, from consumed compressed ones.
    fn count(
        &mut self,
        k: usize,
        n: usize,
        consumed: usize,
    ) -> std::result::Result<(), gostd::Error> {
        self.used += k as i64;
        let (n, l) = (n as i64, &self.limits);
        let over = n > l.max_part_size
            || self.used > l.max_total_size
            || n >= l.ratio_min_size && n > l.max_ratio.saturating_mul(consumed.max(1) as i64);
        if over { Err(err_limit()) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cp437_table() {
        assert_eq!((CP437[0], CP437[0x7F]), ('Ç', '\u{a0}'));
        assert!(!CP437.contains(&'\u{fffd}'));
    }

    #[test]
    fn entry_names() {
        for (name, flags, want) in [
            (&b"word/document.xml"[..], 0, "word/document.xml"),
            (b"caf\x82.xml", 0, "café.xml"),
            ("café.xml".as_bytes(), 0x800, "café.xml"),
            (b"a\xff\xfeb", 0x800, "a\u{fffd}b"),
        ] {
            let h = zip::FileHeader {
                name: name.to_vec(),
                flags,
                ..Default::default()
            };
            assert_eq!(entry_name(&h), want);
        }
    }

    /// package is a zip of one deflated or stored entry a.xml.
    fn package(method: u16, content: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut zw = zip::Writer::new(Vec::new());
        let h = zip::FileHeader {
            name: b"a.xml".to_vec(),
            method,
            ..Default::default()
        };
        zw.create_header(h).unwrap();
        zw.write_all(content).unwrap();
        zw.close().unwrap();
        zw.into_inner()
    }

    /// limits are far above what the tests' entries need.
    const LIMITS: opc::Limits = opc::Limits {
        max_part_size: 1 << 20,
        max_total_size: 1 << 20,
        max_ratio: 2000,
        ratio_min_size: 1 << 10,
        max_entries: 9,
    };

    /// read reads the one entry of a package.
    fn read(data: &[u8], limits: opc::Limits) -> std::result::Result<Vec<u8>, gostd::Error> {
        let zr = zip::Reader::new(Rc::new(data.to_vec())).unwrap();
        Reader {
            limits,
            used: 0,
            decoder: None,
        }
        .read(&zr.file[0])
    }

    #[test]
    fn reading_is_bounded() {
        let content = vec![b'a'; 100 << 10];
        for method in [zip::STORE, zip::DEFLATE] {
            let data = package(method, &content);
            assert_eq!(read(&data, LIMITS).unwrap(), content);
            for l in [
                opc::Limits {
                    max_part_size: 1 << 10,
                    ..LIMITS
                },
                opc::Limits {
                    max_total_size: 1 << 10,
                    ..LIMITS
                },
                opc::Limits {
                    max_ratio: if method == zip::STORE { 0 } else { 5 },
                    ..LIMITS
                },
            ] {
                assert!(read(&data, l).unwrap_err().same(&err_limit()));
            }
        }
        assert_eq!(read(&package(zip::STORE, b""), LIMITS).unwrap(), b"");
    }

    #[test]
    fn a_changed_byte_is_corrupt() {
        let mut data = package(zip::STORE, b"<some/>");
        let i = data.windows(4).position(|w| w == b"some").unwrap();
        data[i] = b'S';
        assert!(read(&data, LIMITS).unwrap_err().same(&zip::err_checksum()));
    }
}
