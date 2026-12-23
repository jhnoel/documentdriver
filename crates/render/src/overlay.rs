use crate::*;
use gostd::image::{Rectangle, Rgba, color::RGBA, pt, rect};
use gostd::math::{hypot, max, min, sincos, to_int};
use gostd::strconv::itoa;

/// Mark is one object to annotate. All coordinates are in points in the
/// rendered page's coordinate system (origin at its top-left, y down), after
/// any group transform has been applied by the caller.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark {
    /// label shown by the ids overlay
    pub id: String,
    /// x, y, w, h of the unrotated box
    pub box_: [f64; 4],
    /// if set, the ids overlay draws this polyline (a connector) instead of the box
    pub path: Vec<[f64; 2]>,
    /// clockwise rotation in degrees about the box centre
    pub rot: f64,
    /// connection sites; the printed number is that of site_numbers, or the
    /// slice index past its end
    pub sites: Vec<[f64; 2]>,
    /// the number of each site, where the file does not count from 0 in
    /// their order
    pub site_numbers: Vec<i64>,
    /// glued connector ends
    pub ends: Vec<[f64; 2]>,
}

/// Overlay selects what Draw paints.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Overlay {
    /// box outlines and an id tag at each box's top-left
    pub ids: bool,
    /// a dot and index number at each connection site
    pub sites: bool,
    /// a ring around each glued connector end
    pub glue: bool,
}

/// KeyEntry maps a number drawn on the image to an object id. Draw returns
/// a key when the page is too dense for id text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeyEntry {
    pub n: i64,
    pub id: String,
}

/// denseThreshold is the object count above which tags show numbers.
pub(crate) const DENSE_THRESHOLD: usize = 24;

/// rgb is an opaque colour.
const fn rgb(r: u8, g: u8, b: u8) -> RGBA {
    RGBA { r, g, b, a: 255 }
}

pub(crate) const COL_BOX: RGBA = rgb(230, 0, 200);
pub(crate) const COL_TAG_BG: RGBA = rgb(255, 235, 0);
pub(crate) const COL_TAG_FG: RGBA = rgb(0, 0, 0);
pub(crate) const COL_SITE: RGBA = rgb(0, 110, 255);
pub(crate) const COL_WHITE: RGBA = rgb(255, 255, 255);
pub(crate) const COL_GLUE: RGBA = rgb(255, 90, 0);

/// Draw paints the overlays onto img, which must show the whole page of
/// width by height points. The point-to-pixel factor is taken from the
/// image size, so it holds whatever the rasteriser rounded to. It returns
/// the number-to-id key when ids were drawn as numbers, else none.
pub fn draw(img: &mut Rgba, width: f64, height: f64, marks: &[Mark], ov: Overlay) -> Vec<KeyEntry> {
    let b = img.bounds();
    let sx = b.dx() as f64 / width;
    let sy = b.dy() as f64 / height;
    let px = |x: f64, y: f64| (b.min.x as f64 + x * sx, b.min.y as f64 + y * sy);
    let mut key = Vec::new();
    if ov.ids {
        key = draw_ids(img, &px, marks);
    }
    if ov.sites {
        for m in marks {
            for (i, s) in m.sites.iter().enumerate() {
                let (x, y) = px(s[0], s[1]);
                disc(img, x, y, 4.0, COL_WHITE);
                disc(img, x, y, 3.0, COL_SITE);
                let (tx, ty) = (to_int(x).wrapping_add(5), to_int(y).wrapping_sub(16));
                let n = m.site_numbers.get(i).map_or(i as i64, |&n| n);
                draw_tag(img, tx, ty, &itoa(n), COL_SITE, COL_WHITE);
            }
        }
    }
    if ov.glue {
        for e in marks.iter().flat_map(|m| &m.ends) {
            let (x, y) = px(e[0], e[1]);
            annulus(img, x, y, 5.5, 9.0, COL_WHITE);
            annulus(img, x, y, 6.5, 8.0, COL_GLUE);
        }
    }
    key
}

/// drawIDs draws shape outlines and ID tags for marks, returning the key entries.
pub(crate) fn draw_ids(
    img: &mut Rgba,
    px: &dyn Fn(f64, f64) -> (f64, f64),
    marks: &[Mark],
) -> Vec<KeyEntry> {
    let mut tags: Vec<(i64, i64, &str)> = Vec::new();
    for m in marks {
        if let Some(&start) = m.path.first() {
            for w in m.path.windows(2) {
                let (x0, y0) = px(w[0][0], w[0][1]);
                let (x1, y1) = px(w[1][0], w[1][1]);
                line(img, x0, y0, x1, y1, COL_BOX);
            }
            let (tx, ty) = px(start[0], start[1]);
            tags.push((to_int(tx), to_int(ty), &m.id));
            continue;
        }
        let [x, y, w, h] = m.box_;
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        let rad = m.rot * std::f64::consts::PI / 180.0;
        let (sin, cos) = sincos(rad);
        let pts = corners.map(|c| {
            let (dx, dy) = (c[0] - cx, c[1] - cy);
            px(cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
        });
        for i in 0..4 {
            let (p, q) = (pts[i], pts[(i + 1) % 4]);
            line(img, p.0, p.1, q.0, q.1, COL_BOX);
        }
        // top-left of the unrotated box; the rotated one for non-zero Rot
        let (tx, ty) = if m.rot != 0.0 { pts[0] } else { px(x, y) };
        tags.push((to_int(tx), to_int(ty), &m.id));
    }
    // Decide between id text and numbers: numbers when dense or when two
    // id tags would overlap.
    let mut numbered = tags.len() > DENSE_THRESHOLD;
    if !numbered {
        let rects: Vec<Rectangle> = tags.iter().map(|t| tag_rect(t.0, t.1, t.2)).collect();
        numbered = (0..rects.len()).any(|i| rects[..i].iter().any(|&o| rects[i].overlaps(o)));
    }
    let mut key = Vec::new();
    for (n, &(x, y, id)) in (1..).zip(&tags) {
        if numbered {
            key.push(KeyEntry {
                n,
                id: id.to_string(),
            });
            draw_tag(img, x, y, &itoa(n), COL_TAG_BG, COL_TAG_FG);
        } else {
            draw_tag(img, x, y, id, COL_TAG_BG, COL_TAG_FG);
        }
    }
    key
}

/// tagRect returns the rectangle bounding a tag of text s at x, y.
pub(crate) fn tag_rect(x: i64, y: i64, s: &str) -> Rectangle {
    let w = s.len() as i64 * FONT_ADVANCE + 4;
    let h = FONT_HEIGHT + 2;
    rect(x, y, x.wrapping_add(w), y.wrapping_add(h))
}

/// moved returns r moved by dx and dy.
fn moved(r: Rectangle, dx: i64, dy: i64) -> Rectangle {
    Rectangle {
        min: pt(r.min.x.wrapping_add(dx), r.min.y.wrapping_add(dy)),
        max: pt(r.max.x.wrapping_add(dx), r.max.y.wrapping_add(dy)),
    }
}

/// drawTag paints text on a filled box with a 1px dark border, nudged to
/// stay inside the image.
pub(crate) fn draw_tag(img: &mut Rgba, x: i64, y: i64, s: &str, bg: RGBA, fg: RGBA) {
    let mut r = tag_rect(x, y, s);
    let b = img.bounds();
    if r.max.x > b.max.x {
        r = moved(r, b.max.x.wrapping_sub(r.max.x), 0);
    }
    if r.max.y > b.max.y {
        r = moved(r, 0, b.max.y.wrapping_sub(r.max.y));
    }
    if r.min.x < b.min.x {
        r = moved(r, b.min.x.wrapping_sub(r.min.x), 0);
    }
    if r.min.y < b.min.y {
        r = moved(r, 0, b.min.y.wrapping_sub(r.min.y));
    }
    fill(img, r, COL_TAG_FG);
    let inner = Rectangle {
        min: pt(r.min.x + 1, r.min.y + 1),
        max: pt(r.max.x - 1, r.max.y - 1),
    };
    fill(img, inner, bg);
    draw_text(img, r.min.x + 2, r.min.y + 1, s, fg);
}

/// fill paints every pixel of rectangle r in the image with colour c.
pub(crate) fn fill(img: &mut Rgba, r: Rectangle, c: RGBA) {
    let r = r.intersect(img.bounds());
    for y in r.min.y..r.max.y {
        for x in r.min.x..r.max.x {
            img.set(x, y, c);
        }
    }
}

/// set paints pixel x, y with colour c if it lies inside the image.
pub(crate) fn set(img: &mut Rgba, x: i64, y: i64, c: RGBA) {
    img.set(x, y, c);
}

/// line draws a straight line from x0, y0 to x1, y1 in colour c.
pub(crate) fn line(img: &mut Rgba, x0: f64, y0: f64, x1: f64, y1: f64, c: RGBA) {
    let n = to_int(max((x1 - x0).abs(), (y1 - y0).abs())).wrapping_add(1);
    // Only the steps on the image are taken, a few before and after it for
    // what an f64 rounds away, so a line far longer than the page costs
    // the page.
    let b = img.rect;
    let (mut t0, mut t1) = (0.0, 1.0);
    for (from, to, least, most) in [
        (x0, x1, b.min.x as f64, b.max.x as f64),
        (y0, y1, b.min.y as f64, b.max.y as f64),
    ] {
        let slack = 2.0 + (from.abs() + to.abs()) * 1e-15;
        let lo = (least - slack - from) / (to - from);
        let hi = (most + slack - from) / (to - from);
        if from == to || lo.is_nan() || hi.is_nan() {
            continue;
        }
        (t0, t1) = (max(t0, min(lo, hi)), min(t1, max(lo, hi)));
    }
    let (mut first, mut last) = (0, n);
    if t0 > 0.0 {
        first = to_int(min(t0, 1.0) * n as f64);
    }
    if t1 < 1.0 {
        last = n.min(to_int(max(t1, -1.0) * n as f64).wrapping_add(1));
    }
    for i in first..=last {
        let t = i as f64 / n as f64;
        set(
            img,
            to_int((x0 + (x1 - x0) * t).round()),
            to_int((y0 + (y1 - y0) * t).round()),
            c,
        );
    }
}

/// disc paints a filled disc of radius r centred at cx, cy.
pub(crate) fn disc(img: &mut Rgba, cx: f64, cy: f64, r: f64, c: RGBA) {
    annulus(img, cx, cy, 0.0, r, c);
}

/// annulus paints the pixels whose distance from (cx, cy) is within
/// [inner, outer].
pub(crate) fn annulus(img: &mut Rgba, cx: f64, cy: f64, inner: f64, outer: f64, c: RGBA) {
    for y in to_int(cy - outer - 1.0)..=to_int(cy + outer + 1.0) {
        for x in to_int(cx - outer - 1.0)..=to_int(cx + outer + 1.0) {
            let d = hypot(x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            if d <= outer && d >= inner {
                set(img, x, y, c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank(w: i64, h: i64) -> Rgba {
        let mut img = Rgba::new(rect(0, 0, w, h));
        img.pix.fill(255);
        img
    }

    fn mark(id: &str, box_: [f64; 4]) -> Mark {
        Mark {
            id: id.into(),
            box_,
            ..Default::default()
        }
    }

    const IDS: Overlay = Overlay {
        ids: true,
        sites: false,
        glue: false,
    };

    #[test]
    fn ids() {
        let mut img = blank(960, 540); // 1 px per pt
        let key = draw(
            &mut img,
            960.0,
            540.0,
            &[mark("s2", [100.0, 100.0, 200.0, 100.0])],
            IDS,
        );
        assert_eq!(key, []);
        assert_eq!(img.at(200, 100), COL_BOX);
        assert_eq!(img.at(150, 150), COL_WHITE);
        assert_eq!(img.at(102, 104), COL_TAG_BG);
    }

    #[test]
    fn scales_to_image() {
        let mut img = blank(1440, 810); // 1.5 px per pt
        draw(
            &mut img,
            960.0,
            540.0,
            &[mark("a", [100.0, 100.0, 200.0, 100.0])],
            IDS,
        );
        assert_eq!(img.at(300, 150), COL_BOX); // x=100+100pt, y=100pt
    }

    /// An outline far longer than the page is drawn where it crosses the
    /// page, at the page's cost.
    #[test]
    fn long_outline() {
        for far in [1e4, 1e10, 1e15, 1e18] {
            let mut img = blank(100, 100);
            let m = Mark {
                path: vec![[50.0, 50.0], [far, 50.0]],
                ..mark("a", [0.0; 4])
            };
            draw(&mut img, 100.0, 100.0, &[m], IDS);
            for x in [69, 79, 89, 99] {
                assert_eq!(img.at(x, 50), COL_BOX, "{far}: pixel {x}");
            }
        }
    }

    #[test]
    fn numbered() {
        let marks: Vec<Mark> = ('A'..='Y')
            .enumerate()
            .map(|(i, c)| mark(&format!("s{c}"), [i as f64 * 30.0, 50.0, 20.0, 20.0]))
            .collect();
        assert_eq!(marks.len(), DENSE_THRESHOLD + 1);
        let key = draw(&mut blank(960, 540), 960.0, 540.0, &marks, IDS);
        assert_eq!(key.len(), marks.len());
        assert_eq!(
            key[3],
            KeyEntry {
                n: 4,
                id: "sD".into()
            }
        );
        // Two tags that would overlap are numbered too.
        let marks = [
            mark("s10", [100.0, 100.0, 50.0, 50.0]),
            mark("s11", [102.0, 102.0, 50.0, 50.0]),
        ];
        assert_eq!(
            draw(&mut blank(960, 540), 960.0, 540.0, &marks, IDS).len(),
            2
        );
    }

    #[test]
    fn sites_and_glue() {
        let mut img = blank(960, 540);
        let m = Mark {
            sites: vec![[150.0, 100.0]],
            ends: vec![[300.0, 300.0]],
            ..mark("s1", [100.0, 100.0, 100.0, 100.0])
        };
        draw(
            &mut img,
            960.0,
            540.0,
            &[m],
            Overlay {
                ids: false,
                sites: true,
                glue: true,
            },
        );
        assert_eq!(img.at(150, 100), COL_SITE);
        assert_eq!(img.at(307, 300), COL_GLUE);
        assert_eq!(img.at(150, 150), COL_WHITE);
    }

    /// A site's tag shows its own number, else its place.
    #[test]
    fn site_numbers() {
        let drawn = |sites: usize, numbers: &[i64]| {
            let mut img = blank(100, 100);
            let m = Mark {
                sites: vec![[50.0, 50.0]; sites],
                site_numbers: numbers.to_vec(),
                ..Default::default()
            };
            let ov = Overlay {
                sites: true,
                ..Default::default()
            };
            draw(&mut img, 100.0, 100.0, &[m], ov);
            img
        };
        assert!(drawn(1, &[0]) == drawn(1, &[]));
        assert!(drawn(2, &[0, 1]) == drawn(2, &[]));
        assert!(drawn(1, &[1]) != drawn(1, &[]));
    }

    /// 90 degrees about the centre (150, 150): a 100x40 box becomes 40x100.
    #[test]
    fn rotated() {
        let mut img = blank(400, 400);
        let m = Mark {
            rot: 90.0,
            ..mark("r", [100.0, 130.0, 100.0, 40.0])
        };
        draw(&mut img, 400.0, 400.0, &[m], IDS);
        assert_eq!(img.at(130, 150), COL_BOX); // left edge of the rotated box
        assert_ne!(img.at(105, 131), COL_BOX);
    }

    /// Marks far outside the image, or nowhere, do not panic.
    #[test]
    fn far_marks() {
        for v in [1e300, -1e300, 9.2e18, f64::NAN, f64::INFINITY] {
            let m = Mark {
                sites: vec![[v, v]],
                ends: vec![[v, v]],
                path: vec![[v, v], [v, v]],
                ..mark("far", [0.0; 4])
            };
            draw(
                &mut blank(40, 40),
                40.0,
                40.0,
                &[m],
                Overlay {
                    ids: true,
                    sites: true,
                    glue: true,
                },
            );
        }
    }
}
