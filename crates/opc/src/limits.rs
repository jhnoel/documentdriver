use crate::*;
use gostd::flate::{Decoder, Exact, err_eof};
use gostd::hash::Crc32;
use gostd::zip::{self, File};
use gostd::{Error, Result};
use std::cell::{Cell, RefCell};
use std::io::Write;

gostd::sentinel! {
    /// ErrLimit is wrapped by every error that reports a package exceeding one
    /// of its Limits.
    pub fn err_limit = "opc: package exceeds a safety limit"
}

/// Limits bound what reading an untrusted package may cost. Every limit is
/// enforced on bytes actually read or entries actually present, never on
/// the sizes a zip header declares, which are attacker data. A zero field
/// takes its value from DefaultLimits.
///
/// Untouched members are never decompressed: Save copies their compressed
/// bytes with zip.Writer.Copy. A copy costs at most the member's
/// compressed bytes, and Open rejects members whose compressed data
/// overlaps another's, so all copies together cost at most the input
/// file's size.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Limits {
    /// MaxPartSize is the most decompressed bytes one part may hold.
    pub max_part_size: i64,
    /// MaxTotalSize is the most decompressed bytes all parts read from one
    /// open package may hold together.
    pub max_total_size: i64,
    /// MaxRatio is the largest ratio of decompressed bytes to compressed
    /// bytes consumed that a member may reach once it has produced at
    /// least RatioMinSize bytes.
    pub max_ratio: i64,
    /// RatioMinSize is the decompressed size below which the ratio is not
    /// checked (small, highly repetitive XML parts compress well).
    pub ratio_min_size: i64,
    /// MaxEntries is the most entries (members and directory entries) the
    /// zip may have.
    pub max_entries: i64,
}

/// DefaultLimits returns the limits Open applies. They were chosen against
/// the corpus (corpus/repos and corpus/web, 1,353 decks, measured
/// 2026-11-13) with a wide margin: largest part 4.8 MB (an MP3), largest
/// package 7.8 MB decompressed, most entries 529, highest ratio 667:1 (a
/// 1.45 MB EMF). Deflate cannot exceed about 1032:1 in one stream, so the
/// ratio limit rejects only near-degenerate members; the byte limits are
/// the main defence.
pub fn default_limits() -> Limits {
    Limits {
        max_part_size: 256 << 20,
        max_total_size: 1 << 30,
        max_ratio: 1000,
        ratio_min_size: 1 << 20,
        max_entries: 20000,
    }
}

impl Limits {
    /// withDefaults fills zero fields from DefaultLimits.
    pub(crate) fn with_defaults(self) -> Limits {
        let d = default_limits();
        let or = |v: i64, d: i64| if v <= 0 { d } else { v };
        Limits {
            max_part_size: or(self.max_part_size, d.max_part_size),
            max_total_size: or(self.max_total_size, d.max_total_size),
            max_ratio: or(self.max_ratio, d.max_ratio),
            ratio_min_size: or(self.ratio_min_size, d.ratio_min_size),
            max_entries: or(self.max_entries, d.max_entries),
        }
    }
}

/// checkEntries enforces MaxEntries and rejects members whose compressed
/// data starts at the same offset as, or overlaps, another member's. Such
/// sharing lets a small file expand into many copies on save or read. The
/// ranges come from the central directory; reading the local headers to
/// find each data offset is one small read per entry. A member whose local
/// header cannot be read is skipped: reading or copying it fails anyway.
pub(crate) fn check_entries(zr: &zip::Reader, l: Limits) -> Result<()> {
    if zr.file.len() as i64 > l.max_entries {
        return Err(limit(format!(
            "{} zip entries (limit {})",
            zr.file.len(),
            l.max_entries
        )));
    }
    let mut spans: Vec<(i64, i64, &File)> = Vec::with_capacity(zr.file.len());
    for f in &zr.file {
        // A broken local header: reading or copying the member fails the
        // same way later, so it shares nothing.
        let Ok(off) = f.data_offset() else {
            continue;
        };
        // The declared size is attacker data: a value that cannot be the
        // length of a range starting at off (it would wrap past i64::MAX)
        // cannot describe real data in this file.
        let end = i64::try_from(f.compressed_size64)
            .ok()
            .filter(|_| off >= 0)
            .and_then(|n| off.checked_add(n));
        let Some(end) = end else {
            return Err(limit(format!(
                "zip entry {} declares an impossible compressed size {}",
                member_name(&f.name),
                f.compressed_size64
            )));
        };
        spans.push((off, end, f));
    }
    gostd::sort::slice(&mut spans, |a, b| a.0 < b.0);
    for w in spans.windows(2) {
        let ((a_off, a_end, a), (b_off, _, b)) = (w[0], w[1]);
        if a_off == b_off || a_end > b_off {
            return Err(limit(format!(
                "zip entries {} and {} share compressed data",
                member_name(&a.name),
                member_name(&b.name)
            )));
        }
    }
    Ok(())
}

/// limit is limitf as an error value.
fn limit(what: String) -> Error {
    Error::of(limitf(what))
}

/// member_name is a zip entry's name as text: as in Go's JSON, each byte
/// that is not UTF-8 is U+FFFD.
pub(crate) fn member_name(name: &[u8]) -> String {
    gostd::fmt::s_bytes(name)
}

/// The most bytes one step of [`Budget::stream`] hands on.
const CHUNK: i64 = 32 << 10;

impl Package {
    /// checkSave refuses a save whose package the limits it was opened under
    /// would not let be read back, with the error reading it would give, from
    /// the sizes of the changed parts and the directory's of the others: a part
    /// over MaxPartSize, more than MaxEntries entries, or XML parts (by
    /// extension: what a reader reads; media it may never open) over
    /// MaxTotalSize together. An input already over the total is not refused.
    pub(crate) fn check_save(&self, changes: &Changes) -> Result<()> {
        let lim = self.limits;
        let mut entries = self.zr.borrow().file.len() as i64;
        let (mut before, mut after) = (0u64, 0u64);
        let mut total = None; // the part that takes the XML parts past MaxTotalSize
        for (m, change) in &changes.members {
            let was = m.zf.as_ref().map_or(0, |f| f.uncompressed_size64);
            let mut now = was;
            if m.deleted.get() {
                now = 0;
                entries -= i64::from(m.zf.is_some());
            } else if let Some(change) = change {
                now = change.size();
                if now > lim.max_part_size as u64 {
                    return Err(part_too_large(&m.name, lim.max_part_size));
                }
                entries += i64::from(m.zf.is_none());
            }
            if !matches!(
                gostd::strings::to_lower(extension(&m.name)).as_str(),
                "xml" | "rels"
            ) {
                continue;
            }
            before = before.saturating_add(was);
            after = after.saturating_add(now);
            if after > lim.max_total_size as u64 {
                total = total.or(Some(&m.name));
            }
        }
        if let Some((last, _)) = changes.members.last()
            && entries > lim.max_entries
        {
            // Only an added part takes the count past what open allowed.
            let what = format!("{entries} zip entries (limit {})", lim.max_entries);
            return Err(part_error(&last.name, limit(what)));
        }
        if let Some(name) = total
            && before <= lim.max_total_size as u64
        {
            let max = lim.max_total_size;
            let what = format!("parts read decompress to more than {max} bytes in total");
            return Err(part_error(name, limit(what)));
        }
        Ok(())
    }
}

/// PartTooLarge is the refusal of a part named name that would hold more
/// than max bytes: what reading it back would give.
pub fn part_too_large(name: &str, max: i64) -> Error {
    let what = format!("part decompresses to more than {max} bytes");
    part_error(name, limit(what))
}

/// part_error is a PartError of the part named name.
pub(crate) fn part_error(name: &str, err: Error) -> Error {
    Error::of(PartError {
        name: name.into(),
        err,
    })
}

impl Limits {
    /// checkRatio refuses a member of n bytes compressed to c whose ratio
    /// reading it whole would refuse.
    pub(crate) fn check_ratio(&self, n: u64, c: u64) -> Result<()> {
        let max = self.max_ratio;
        if n >= self.ratio_min_size as u64 && n > (max as u64).saturating_mul(c.max(1)) {
            return Err(limit(format!(
                "part decompresses at more than {max}:1 ({n} bytes from {c})"
            )));
        }
        Ok(())
    }
}

/// budget is the decompressed byte allowance left for one open package. It
/// also keeps one decompressor, reset for each member, so reading many
/// small parts does not allocate a window each.
#[derive(Default)]
pub(crate) struct Budget {
    pub(crate) limits: Limits,
    pub(crate) used: Cell<i64>,
    /// turn counts the calls of Package::reset_reads.
    pub(crate) turn: Cell<u64>,
    pub(crate) fr: RefCell<Option<Decoder>>,
}

impl Budget {
    /// new returns the whole allowance of l.
    pub(crate) fn new(limits: Limits) -> Budget {
        Budget {
            limits,
            ..Default::default()
        }
    }

    /// read decompresses a member within the limits. It decompresses from the
    /// raw stream itself so that it can count the compressed bytes the
    /// decompressor actually consumed, and checks the CRC-32 and size against
    /// the central directory as archive/zip does.
    pub(crate) fn read(&self, f: &File) -> Result<Vec<u8>> {
        // Read into one buffer sized from the declared size, so the part is
        // held once: no doubling buffer. The declared size is attacker data,
        // so it only sizes the first allocation, bounded by what the limits
        // let this member decompress to; the bytes actually read are what
        // the limits count.
        let size = f.uncompressed_size64.min(self.grow_limit(f) as u64);
        let mut b = Vec::with_capacity(size as usize);
        self.stream(f, &mut b)?;
        Ok(b)
    }

    /// stream decompresses member f into w within the limits, checking the
    /// size and CRC-32 as read does, without holding the whole member.
    pub(crate) fn stream(&self, f: &File, w: &mut dyn Write) -> Result<()> {
        // A damaged local header is reported before an unknown method.
        let raw = f.raw()?;
        let mut lr = LimitReader {
            b: self,
            n: 0,
            crc: Crc32::new(),
            before: 0,
            ratio_passed: false,
        };
        match f.method {
            zip::STORE => {
                let mut pos = 0;
                loop {
                    let p = raw.at(pos as u64, lr.room())?;
                    pos += p.len();
                    lr.crc.write(&p);
                    w.write_all(&p)?;
                    lr.count(p.len(), pos)?;
                    if p.is_empty() {
                        break;
                    }
                }
            }
            zip::DEFLATE => {
                let raw = f.open_raw()?;
                // Taken, not borrowed: w may read another part.
                let mut fr = self.fr.take().unwrap_or_default();
                fr.reset();
                let done = lr.inflate(&mut fr, &raw, w);
                self.fr.replace(Some(fr));
                done?;
            }
            _ => return Err(zip::err_algorithm()),
        }
        if lr.n as u64 != f.uncompressed_size64 {
            return Err(zip::err_format());
        }
        if lr.crc.sum() != f.crc32 && f.crc32 != 0 {
            return Err(zip::err_checksum());
        }
        Ok(())
    }

    /// growLimit is the most member f may decompress to within the limits:
    /// the part and remaining total sizes, and the ratio to its compressed
    /// size when that applies.
    pub(crate) fn grow_limit(&self, f: &File) -> i64 {
        let lim = self.limits;
        let n = lim
            .max_part_size
            .min((lim.max_total_size - self.used.get()).max(0));
        match i64::try_from(f.compressed_size64)
            .ok()
            .and_then(|c| c.checked_mul(lim.max_ratio.max(1)))
        {
            Some(c) => n.min(lim.ratio_min_size.max(c)),
            None => n,
        }
    }

    /// countText counts the n bytes of a part's text decoded from UTF-16,
    /// which is held beside the stored bytes, within the limits of a part and
    /// of all parts read.
    pub(crate) fn count_text(&self, n: usize) -> Result<()> {
        let (part, total) = (self.limits.max_part_size, self.limits.max_total_size);
        let n = i64::try_from(n).unwrap_or(i64::MAX);
        if n > part {
            return Err(limit(format!(
                "part decompresses to more than {part} bytes"
            )));
        }
        if n > total - self.used.get() {
            return Err(over_total(total));
        }
        self.used.set(self.used.get() + n);
        Ok(())
    }

    /// reread counts n bytes read before, and dropped since (Part::forget),
    /// as read again: what decompressing them again would count, and the
    /// error it would give when they no longer fit in the total.
    pub(crate) fn reread(&self, n: usize) -> Result<()> {
        let max = self.limits.max_total_size;
        let used = self.used.get().saturating_add(n as i64);
        if used > max {
            self.used.set(self.used.get().max(max.saturating_add(1)));
            return Err(over_total(max));
        }
        self.used.set(used);
        Ok(())
    }
}

/// over_total is the error of reads past the total limit max.
fn over_total(max: i64) -> Error {
    limit(format!(
        "parts read decompress to more than {max} bytes in total"
    ))
}

/// limitReader enforces the per-part, total and ratio limits while a
/// member is decompressed.
struct LimitReader<'a> {
    b: &'a Budget,
    n: i64,
    crc: Crc32,
    /// what the member had consumed at the count before
    before: usize,
    /// the whole member stays within the ratio
    ratio_passed: bool,
}

impl LimitReader<'_> {
    /// room is the most bytes to decompress next: never more than one past
    /// any limit.
    fn room(&self) -> usize {
        let lim = self.b.limits;
        let left = (lim.max_part_size - self.n).min(lim.max_total_size - self.b.used.get());
        left.saturating_add(1).clamp(0, CHUNK) as usize
    }

    /// count adds n bytes, just decompressed, to what was read, enforcing
    /// the part and total limits; consumed is how many compressed bytes the
    /// member took so far.
    fn count(&mut self, n: usize, consumed: usize) -> Result<()> {
        let lim = self.b.limits;
        self.n += n as i64;
        self.b.used.set(self.b.used.get() + n as i64);
        if self.n > lim.max_part_size {
            return Err(limit(format!(
                "part decompresses to more than {} bytes",
                lim.max_part_size
            )));
        }
        if self.b.used.get() > lim.max_total_size {
            return Err(over_total(lim.max_total_size));
        }
        self.before = consumed;
        Ok(())
    }

    /// check_ratio decompresses raw from its start, counting the compressed
    /// bytes exactly as each portion takes them, and gives the error when
    /// that passes the ratio before anything else stops it.
    fn check_ratio(&mut self, raw: &[u8]) -> Result<()> {
        let lim = self.b.limits;
        let used = self.b.used.get() - self.n;
        let most = lim.max_part_size.min(lim.max_total_size - used);
        let mut d = Exact::new();
        let mut n = 0;
        while n <= most {
            let (p, err) =
                d.next_portion(raw, (most - n).saturating_add(1).clamp(0, CHUNK) as usize);
            n += p.len() as i64;
            let consumed = d.consumed() as i64;
            if n <= most
                && n >= lim.ratio_min_size
                && n > lim.max_ratio.saturating_mul(consumed.max(1))
            {
                self.b.used.set(used + n);
                return Err(limit(format!(
                    "part decompresses at more than {}:1 ({n} bytes from {consumed})",
                    lim.max_ratio
                )));
            }
            if err.is_some() {
                break;
            }
        }
        Ok(())
    }

    /// inflate decompresses raw with fr into w. A limit that trips wins over
    /// an error of the stream, and what was decompressed before either is
    /// written.
    fn inflate(&mut self, fr: &mut Decoder, raw: &[u8], w: &mut dyn Write) -> Result<()> {
        loop {
            let mut n = 0;
            let mut err = None;
            let room = self.room();
            if room > 0 {
                // The bytes stay in the decoder until its next call.
                let (p, e) = fr.next_portion(raw, room);
                n = p.len();
                err = e;
                self.crc.write(p);
                w.write_all(p)?;
            }
            let before = self.before as i64 - 1;
            self.count(n, fr.consumed())?;
            // The decoder reads ahead of what it hands out, but had read no
            // further than this: near the ratio, count exactly.
            // An error can come up to a window of output early.
            let lim = self.b.limits;
            let n = if err.is_some() {
                self.n + CHUNK
            } else {
                self.n
            };
            if !self.ratio_passed
                && n >= lim.ratio_min_size
                && n > lim.max_ratio.saturating_mul(before.max(1))
            {
                self.check_ratio(raw)?;
                self.ratio_passed = true;
            }
            match err {
                Some(e) if e.same(&err_eof()) => return Ok(()),
                Some(e) => return Err(e),
                None => {}
            }
        }
    }
}
