/// maxScanBlocks bounds the 8 by 8 blocks the scans of one JPEG picture
/// visit in all. A progressive picture has about 10 scans; the largest
/// Rasterise draws (maxImagePixels) may have more than 40 of one full
/// component each, one of a megapixel more than 2,000.
const MAX_SCAN_BLOCKS: i64 = 1 << 25;

/// tooManyScans reports whether data is a JPEG whose scans visit more
/// than maxScanBlocks blocks in all, read from its markers alone. It
/// walks the segments as the decoder does; what the decoder refuses is
/// left to it.
pub(crate) fn too_many_scans(data: &[u8]) -> bool {
    if !data.starts_with(&[0xff, 0xd8]) {
        return false;
    }
    let (mut units, mut blocks) = (0i64, 0i64);
    let mut per_unit = [0i64; 256]; // by component id: its blocks in one MCU
    let mut i = 2;
    while i + 1 < data.len() {
        let m = data[i + 1];
        if data[i] != 0xff || m == 0 || m == 0xff {
            i += 1; // entropy-coded data or fill
            continue;
        }
        i += 2;
        if (0xd0..=0xd7).contains(&m) {
            continue;
        }
        if m == 0xd9 || i + 2 > data.len() {
            return false;
        }
        let n = u16::from_be_bytes([data[i], data[i + 1]]) as usize;
        if n < 2 || i + n > data.len() {
            return false;
        }
        let seg = &data[i + 2..i + n];
        i += n;
        match m {
            0xc0..=0xc2 => {
                if seg.len() < 6 || seg.len() != 6 + 3 * seg[5] as usize {
                    return false;
                }
                units = frame_units(seg, &mut per_unit);
            }
            0xda if !seg.is_empty() => {
                for id in seg[1..].iter().step_by(2).take(seg[0] as usize) {
                    blocks += units * per_unit[*id as usize];
                }
                if blocks > MAX_SCAN_BLOCKS {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// frameUnits returns the number of MCUs of the frame whose header is
/// seg (its length already checked), and sets each component's blocks in
/// one of them. The sampling factors of a single component do not count.
fn frame_units(seg: &[u8], per_unit: &mut [i64; 256]) -> i64 {
    let (mut max_h, mut max_v) = (1i64, 1i64);
    for c in seg[6..].as_chunks::<3>().0 {
        let (mut h, mut v) = ((c[1] >> 4) as i64, (c[1] & 0x0f) as i64);
        if seg[5] == 1 {
            (h, v) = (1, 1);
        }
        (max_h, max_v) = (max_h.max(h), max_v.max(v));
        per_unit[c[0] as usize] = h * v;
    }
    let height = u16::from_be_bytes([seg[1], seg[2]]) as i64;
    let width = u16::from_be_bytes([seg[3], seg[4]]) as i64;
    ((width + 8 * max_h - 1) / (8 * max_h)) * ((height + 8 * max_v - 1) / (8 * max_v))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gray progressive JPEG of side by side pixels, side at most 1024,
    /// whose n scans hold no coefficient but zero.
    fn scans_jpeg(side: u16, n: usize) -> Vec<u8> {
        let [hi, lo] = side.to_be_bytes();
        let mut b = vec![0xff, 0xd8, 0xff, 0xdb, 0, 67, 0];
        b.extend([1; 64]);
        b.extend([0xff, 0xc2, 0, 11, 8, hi, lo, hi, lo, 1, 1, 0x22, 0]);
        // One AC code, 0: a run of 2^14 and 14 more bits of ended blocks.
        b.extend([0xff, 0xc4, 0, 20, 0x10, 1]);
        b.extend([0; 15]);
        b.push(0xe0);
        b.extend([0xff, 0xda, 0, 8, 1, 1, 0, 1, 63, 0, 0x7f, 0xff, 0].repeat(n));
        b.extend([0xff, 0xd9]);
        b
    }

    /// The bound on a JPEG's scanned blocks: a picture of 1024 by 1024
    /// pixels has 16,384 blocks a scan, so 2,048 scans are its most, and a
    /// small one may have more.
    #[test]
    fn scan_bound() {
        for (side, scans, want) in [
            (1024, 10, false),
            (1024, 2048, false),
            (1024, 2049, true),
            (16, 5000, false),
        ] {
            let got = too_many_scans(&scans_jpeg(side, scans));
            assert_eq!(got, want, "{scans} scans of side {side}");
        }
        // Three components, 4:2:0: 6 blocks to an MCU of 16 by 16.
        let seg = [8, 0, 33, 0, 16, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1];
        let mut per = [0; 256];
        assert_eq!(frame_units(&seg, &mut per), 3);
        assert_eq!(per[1..4], [4, 1, 1]);
        assert!(gostd::image::decode(&scans_jpeg(1024, 10)).is_ok());
        let b = scans_jpeg(16, 2);
        for i in 0..b.len() {
            too_many_scans(&b[..i]);
        }
    }

    /// A picture past the bound is left out with a note, as one that does
    /// not decode is.
    #[test]
    fn scan_bound_note() {
        let draw = |scans| {
            let image = crate::Image {
                frame: geom::scale(4.0, 4.0),
                type_: "image/jpeg".into(),
                data: scans_jpeg(1024, scans).into(),
                ..Default::default()
            };
            let item = crate::Item {
                kind: crate::IMAGE_ITEM,
                image: Some(std::rc::Rc::new(image)),
                ..Default::default()
            };
            let groups = vec![crate::Group {
                id: "g".into(),
                items: vec![item],
                ..Default::default()
            }];
            let s = crate::Scene {
                w: 4.0,
                h: 4.0,
                groups,
                ..Default::default()
            };
            crate::rasterise(&s, 1.0).unwrap().1
        };
        assert!(draw(10).is_empty());
        assert_eq!(draw(2049), ["g: picture not drawn: too many JPEG scans"]);
    }
}
