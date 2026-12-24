use gostd::errors::path_error;
use gostd::image::{Rgba, png, rect};
use gostd::math::to_int;
use gostd::strconv::{format_float, itoa};
use gostd::strings::trim_suffix;
use gostd::time::Duration;
use gostd::{Result, errorf, path};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};

/// DefaultScale is the default resolution in pixels per point.
pub const DEFAULT_SCALE: f64 = 1.5;

/// DefaultTimeout bounds each external process (soffice, rasteriser).
pub const DEFAULT_TIMEOUT: Duration = 120000000000;

gostd::sentinel! {
    /// ErrNoSoffice is returned when LibreOffice cannot be found.
    pub fn err_no_soffice = "render: soffice (LibreOffice) not found; add it to PATH"
}

gostd::sentinel! {
    /// ErrNoRasteriser is returned when no PDF rasteriser can be found.
    pub fn err_no_rasteriser = "render: no PDF rasteriser found (need pdftoppm, mutool or gs on PATH)"
}

/// Options controls one render.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Options {
    /// pixels per point; DefaultScale when zero
    pub scale: f64,
    /// per external process; DefaultTimeout when zero
    pub timeout: Duration,
}

/// Renderer converts files with headless LibreOffice and caches the PDF of
/// each file (by sha256 of its bytes) for the lifetime of the Renderer. It
/// is not safe for concurrent use. Call Close to remove the temporary files.
#[derive(Debug, Default)]
pub struct Renderer {
    dir: String,
    /// file sha256 -> pdf path
    pdf: RefCell<BTreeMap<String, String>>,
    soffice: String,
    raster: String,
}

/// mkdir_temp is Go's os.MkdirTemp in the default directory: a new
/// directory of the user's own, prefix and a random number its name.
fn mkdir_temp(prefix: &str) -> Result<String> {
    let mut dir = gostd::os::temp_dir();
    if dir.is_empty() {
        dir = "/tmp".to_string();
    }
    if !dir.ends_with(std::path::MAIN_SEPARATOR) {
        dir.push(std::path::MAIN_SEPARATOR);
    }
    #[cfg_attr(not(unix), allow(unused_mut))] // only Unix has a mode to set
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    let mut attempt = 0;
    loop {
        let mut b = [0; 4];
        gostd::rand::fill(&mut b)?;
        let name = format!("{dir}{prefix}{}", u32::from_ne_bytes(b));
        match builder.create(gostd::os::path(&name)) {
            Ok(()) => return Ok(name),
            Err(e) if e.kind() == ErrorKind::AlreadyExists && attempt < 10000 => attempt += 1,
            Err(e) => return Err(path_error("mkdir", &name, e)),
        }
    }
}

/// New returns a Renderer using sofficePath as the LibreOffice binary; when
/// it is empty the binary is searched for on PATH and in the default
/// locations. The caller reads its own environment variable and passes the
/// value, so the shared package names no format's variable. It fails if
/// LibreOffice or a rasteriser is missing, with ErrNoSoffice or
/// ErrNoRasteriser.
pub fn new(soffice_path: &str) -> Result<Renderer> {
    let so = soffice::find(soffice_path, "soffice", soffice::DEFAULT_PATHS);
    if so.is_empty() {
        return Err(err_no_soffice());
    }
    let raster = ["pdftoppm", "mutool", "gs"]
        .into_iter()
        .map(|n| {
            soffice::find(
                "",
                n,
                &[
                    &format!("/opt/homebrew/bin/{n}"),
                    &format!("/usr/local/bin/{n}"),
                ],
            )
        })
        .find(|p| !p.is_empty())
        .ok_or_else(err_no_rasteriser)?;
    Ok(Renderer {
        dir: mkdir_temp("render-")?,
        pdf: RefCell::default(),
        soffice: so,
        raster,
    })
}

impl Renderer {
    /// Close removes the Renderer's temporary files.
    pub fn close(&self) -> Result<()> {
        match std::fs::remove_dir_all(gostd::os::path(&self.dir)) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(path_error("unlinkat", &self.dir, e)),
            _ => Ok(()),
        }
    }

    /// Conversions returns the number of distinct files converted so far: the
    /// size of the PDF cache.
    pub fn conversions(&self) -> i64 {
        self.pdf.borrow().len() as i64
    }

    /// Convert returns the PDF of file, converting it at most once per distinct
    /// file content. name is the base name the caller wants LibreOffice to see
    /// ("deck.pptx" for pptx, "drawing.vsdx" for vsdx): the file is copied
    /// under name in the work directory, so odd file names cannot confuse
    /// soffice, and the PDF is the stem of name with a .pdf extension. A name
    /// with a path separator or without an extension is an error. filter is
    /// soffice's --convert-to value ("pdf" when empty); the caller names the
    /// format's filter (for example the impress filter that exports hidden
    /// slides).
    pub fn convert(
        &self,
        file: &str,
        name: &str,
        filter: &str,
        timeout: Duration,
    ) -> Result<String> {
        let ext = path::ext(name);
        if name.contains(['/', '\\']) || ext.is_empty() || ext == "." {
            let name = gostd::fmt::q(name);
            return Err(errorf!(
                "render: Convert name {name} must be a base name with an extension"
            ));
        }
        let filter = if filter.is_empty() { "pdf" } else { filter };
        let b = gostd::os::read_file(file)?;
        let key = gostd::hex::encode_to_string(&gostd::hash::sha256(&b));
        let known = self.pdf.borrow().get(&key).cloned();
        if let Some(p) = known {
            return Ok(p);
        }
        let work = path::join(&[&self.dir, &key[..16]]);
        std::fs::create_dir_all(gostd::os::path(&work))
            .map_err(|e| path_error("mkdir", &work, e))?;
        let src = path::join(&[&work, name]);
        std::fs::write(gostd::os::path(&src), &b).map_err(|e| path_error("open", &src, e))?;
        let profile = path::join(&[&work, "profile"]);
        let install = format!("-env:UserInstallation=file://{profile}");
        let run = soffice::run(
            timeout,
            &work,
            &self.soffice,
            &[
                &install,
                "--headless",
                "--norestore",
                "--nolockcheck",
                "--nodefault",
                "--nologo",
                "--convert-to",
                filter,
                "--outdir",
                &work,
                &src,
            ],
        );
        let pdf = path::join(&[&work, &format!("{}.pdf", trim_suffix(name, ext))]);
        let out = match run {
            (out, Ok(())) => out,
            (out, Err(err)) => {
                let tail = tail(&out);
                return Err(
                    errorf!(wrap err; "render: LibreOffice could not convert {file}: {err}{tail}"),
                );
            }
        };
        if !std::fs::metadata(gostd::os::path(&pdf)).is_ok_and(|st| st.len() > 0) {
            return Err(errorf!(
                "render: LibreOffice produced no PDF for {file}{}",
                tail(&out)
            ));
        }
        self.pdf.borrow_mut().insert(key, pdf.clone());
        Ok(pdf)
    }

    /// Rasterise renders page of pdf at dpi, returning the decoded image or an error.
    pub fn rasterise(&self, pdf: &str, page: i64, dpi: f64, timeout: Duration) -> Result<Rgba> {
        let dir = path::dir(pdf);
        let pg = itoa(page);
        let d = format_float(dpi, 'f', 3, 64);
        let png1 = path::join(&[&dir, &format!("page-{pg}.png")]);
        let tool = path::base(&self.raster);
        let args: Vec<String> = match tool {
            "pdftoppm" => [
                "-png",
                "-singlefile",
                "-r",
                &d,
                "-f",
                &pg,
                "-l",
                &pg,
                pdf,
                trim_suffix(&png1, ".png"),
            ]
            .map(String::from)
            .into(),
            "mutool" => ["draw", "-q", "-r", &d, "-o", &png1, pdf, &pg]
                .map(String::from)
                .into(),
            // gs
            _ => vec![
                "-q".into(),
                "-dNOPAUSE".into(),
                "-dBATCH".into(),
                "-dSAFER".into(),
                "-sDEVICE=png16m".into(),
                "-dTextAlphaBits=4".into(),
                "-dGraphicsAlphaBits=4".into(),
                format!("-r{d}"),
                format!("-dFirstPage={pg}"),
                format!("-dLastPage={pg}"),
                format!("-sOutputFile={png1}"),
                pdf.into(),
            ],
        };
        // A picture of an earlier call; a failure shows when the tool runs.
        std::fs::remove_file(gostd::os::path(&png1)).ok();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (out, err) = soffice::run(timeout, &dir, &self.raster, &args);
        if let Err(err) = err {
            let tail = tail(&out);
            return Err(errorf!(wrap err; "render: {tool} failed for page {page}: {err}{tail}"));
        }
        let Ok(mut f) = std::fs::File::open(gostd::os::path(&png1)) else {
            return Err(errorf!(
                "render: {tool} produced no image for page {page}{}",
                tail(&out)
            ));
        };
        let mut data = Vec::new();
        f.read_to_end(&mut data)
            .map_err(|e| path_error("read", &png1, e))?;
        decode_rgba(&data)
    }
}

/// CountPages counts page objects in the PDF; 0 means it could not tell
/// (for example page objects inside compressed object streams).
pub fn count_pages(pdf: &str) -> i64 {
    gostd::os::read_file(pdf).map_or(0, |b| page_objects(&b))
}

/// page_objects counts the matches of `/Type\s*/Page[^s]`.
fn page_objects(b: &[u8]) -> i64 {
    /// The length of the match at the start of b.
    fn matches(b: &[u8]) -> Option<usize> {
        let mut rest = b.strip_prefix(b"/Type")?;
        while let [b' ' | b'\t' | b'\n' | b'\r' | 0x0c, r @ ..] = rest {
            rest = r;
        }
        let rest = rest.strip_prefix(b"/Page")?;
        match gostd::unicode::utf8::decode_rune(rest) {
            (_, 0) | ('s', _) => None,
            (_, w) => Some(b.len() - rest.len() + w),
        }
    }
    let (mut n, mut i) = (0, 0);
    while i < b.len() {
        match matches(&b[i..]) {
            Some(w) => (n, i) = (n + 1, i + w),
            None => i += 1,
        }
    }
    n
}

/// decodeRGBA decodes the PNG data into a new RGBA image.
fn decode_rgba(data: &[u8]) -> Result<Rgba> {
    let im = png::decode(data)?;
    let b = im.bounds();
    let mut out = Rgba::new(rect(0, 0, b.dx(), b.dy()));
    for y in 0..b.dy() {
        for x in 0..b.dx() {
            out.set(x, y, im.at(b.min.x + x, b.min.y + y));
        }
    }
    Ok(out)
}

/// CropToPage returns an image holding only one page's own size from
/// img, the raster of a LibreOffice PDF page. LibreOffice exports
/// every PDF page with one uniform size, the union of all pages'
/// sizes, and draws each page's content at the top-left, so img can
/// be wider or taller than the page it shows; the pages' own width
/// and height w and h (points, the read view's size) at scale pixels
/// per point are that page's size at the scale, and the extra right
/// and bottom margins are cut away. The crop is rounded to a pixel
/// and clamped to the raster (never padded or stretched: a page
/// nearer than a pixel to the raster's edge still gives the raster's
/// size). When w, h and scale are not positive, finite numbers the
/// page has no size to crop to, and img itself is returned.
pub fn crop_to_page(img: Rgba, w: f64, h: f64, scale: f64) -> Rgba {
    if [w, h, scale].iter().any(|&v| !(v > 0.0 && v.is_finite())) {
        return img;
    }
    let b = img.bounds();
    let (mut wpx, mut hpx) = (b.dx(), b.dy());
    let fw = (w * scale).round();
    if fw < wpx as f64 {
        wpx = to_int(fw);
    }
    let fh = (h * scale).round();
    if fh < hpx as f64 {
        hpx = to_int(fh);
    }
    if wpx <= 0 || hpx <= 0 || (wpx == b.dx() && hpx == b.dy()) {
        return img;
    }
    let mut out = Rgba::new(rect(0, 0, wpx, hpx));
    let row = wpx as usize * 4;
    for (y, dst) in (0..).zip(out.pix.chunks_exact_mut(row)) {
        let src = img.pix_offset(b.min.x, b.min.y + y) as usize;
        dst.copy_from_slice(&img.pix[src..src + row]);
    }
    out
}

/// crop_to_content cuts away the border of img that has the one colour of its
/// top left pixel, all but margin pixels, and returns the picture with the
/// place in img of its top left pixel. A picture of one colour is kept whole.
pub fn crop_to_content(img: Rgba, margin: i64) -> (Rgba, [i64; 2]) {
    let b = img.bounds();
    let (w, h) = (b.dx(), b.dy());
    let (Some(paper), true) = (img.pix.get(..4), w > 0 && h > 0) else {
        return (img, [0, 0]);
    };
    let (mut left, mut right, mut top, mut bottom) = (w, -1, h, -1);
    for (y, row) in (0..h).zip(img.pix.chunks_exact(w as usize * 4)) {
        let mut inked = row
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, p)| *p != paper);
        let Some((first, _)) = inked.next() else {
            continue;
        };
        let last = inked.next_back().map_or(first, |(x, _)| x);
        (left, right) = (left.min(first as i64), right.max(last as i64));
        (top, bottom) = (top.min(y), y);
    }
    if right < 0 {
        return (img, [0, 0]);
    }
    let (x, y) = ((left - margin).max(0), (top - margin).max(0));
    let (x1, y1) = ((right + 1 + margin).min(w), (bottom + 1 + margin).min(h));
    let mut out = Rgba::new(rect(0, 0, x1 - x, y1 - y));
    let row = (x1 - x) as usize * 4;
    for (y, dst) in (y..).zip(out.pix.chunks_exact_mut(row)) {
        let src = ((y * w + x) * 4) as usize;
        dst.copy_from_slice(&img.pix[src..src + row]);
    }
    (out, [x, y])
}

/// CONTENT is the --region of a picture cut to what is drawn on the page.
pub const CONTENT: &str = "content";

/// REGION_HELP is the help of a render command's --region flag.
pub const REGION_HELP: &str = "content: cut the picture to what is drawn, with a small margin (default: the whole page); the result's region [x, y, width, height] says which part of the page it is, in points";

/// crop_region cuts img, a page drawn at scale, to what is drawn on it when
/// region is CONTENT, and returns the part of the page it shows for the
/// result's region, empty for the whole page.
pub fn crop_region(img: Rgba, region: &str, scale: f64) -> (Rgba, Vec<gostd::json::Number>) {
    if region != CONTENT {
        return (img, Vec::new());
    }
    let margin = to_int((CONTENT_MARGIN * scale).ceil());
    let (img, [x, y]) = crop_to_content(img, margin);
    let b = img.bounds();
    let shown = [x, y, b.dx(), b.dy()].map(|n| geom::format_num(n as f64 / scale).into());
    (img, shown.into())
}

/// The margin crop_region leaves around what is drawn, in points.
const CONTENT_MARGIN: f64 = 9.0;

/// EncodePNG writes img as a PNG.
pub fn encode_png(w: &mut dyn Write, img: &Rgba) -> Result<()> {
    w.write_all(&png::encode(img)?)?;
    Ok(())
}

/// tail returns the last 400 bytes of output as a colon-prefixed suffix, or empty.
fn tail(out: &[u8]) -> String {
    use gostd::unicode::{is_space, utf8};
    let mut s = out;
    while let (r, w @ 1..) = utf8::decode_rune(s)
        && is_space(r)
    {
        s = &s[w..];
    }
    while let (r, w @ 1..) = utf8::decode_last_rune(s)
        && is_space(r)
    {
        s = &s[..s.len() - w];
    }
    if s.is_empty() {
        return String::new();
    }
    format!(": {}", utf8::lossy(&s[s.len().saturating_sub(400)..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gostd::image::color::RGBA;

    #[test]
    fn convert_refuses_names() {
        let r = Renderer::default();
        for name in ["a/b.pptx", "deck", "deck."] {
            let err = r
                .convert("none", name, "", DEFAULT_TIMEOUT)
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                format!("render: Convert name \"{name}\" must be a base name with an extension")
            );
        }
        assert_eq!(r.conversions(), 0);
    }

    #[test]
    fn page_counts() {
        for (b, n) in [
            (&b""[..], 0),
            (b"/Type /Pages /Type\n/Page /Type/Page>", 2),
            (b"/Type/Page/Type/Page ", 1), // the first match takes the second's slash
            (b"/Type/Page", 0),
            (b"/Type /Page\xff/Type \x0c/Page\n", 2),
            (b"/Type\x0b/Page ", 0),
        ] {
            assert_eq!(page_objects(b), n, "{}", b.escape_ascii());
        }
    }

    #[test]
    fn tails() {
        assert_eq!(tail(b" \n"), "");
        assert_eq!(tail("\u{a0} x\u{2028}\n".as_bytes()), ": x");
        assert_eq!(
            tail("é".repeat(300).as_bytes()),
            format!(": {}", "é".repeat(200))
        );
        assert_eq!(
            tail(format!("{}a", "é".repeat(300)).as_bytes()),
            format!(": \u{fffd}{}a", "é".repeat(199))
        );
    }

    /// The raster is cut to one page's own size at the scale, keeping its
    /// top-left content; a page as large, or of no size, leaves it whole.
    #[test]
    fn crops() {
        let mut img = Rgba::new(rect(0, 0, 8, 6));
        for y in 0..6 {
            for x in 0..8 {
                img.set(
                    x,
                    y,
                    RGBA {
                        r: x as u8,
                        g: y as u8,
                        b: 0,
                        a: 255,
                    },
                );
            }
        }
        for (w, h, scale, width, height) in [
            (5.0, 4.0, 1.0, 5, 4),
            (5.0, 2.0, 2.0, 8, 4),
            (2.5, 1.5, 2.0, 5, 3),
            (3.6, 3.4, 1.0, 4, 3),
            (8.0, 6.0, 1.0, 8, 6),
            (100.0, 100.0, 1.0, 8, 6),
            (0.0, 4.0, 1.0, 8, 6),
            (-5.0, 4.0, 1.0, 8, 6),
            (5.0, 4.0, 0.0, 8, 6),
            (5.0, 4.0, -1.0, 8, 6),
            (f64::NAN, 4.0, 1.0, 8, 6),
            (5.0, f64::INFINITY, 1.0, 8, 6),
            (5.0, 4.0, f64::INFINITY, 8, 6),
        ] {
            let got = crop_to_page(img.clone(), w, h, scale);
            assert_eq!(
                (got.bounds().dx(), got.bounds().dy()),
                (width, height),
                "{w} {h} {scale}"
            );
            for (x, y) in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
                assert_eq!(got.at(x, y), img.at(x, y));
            }
        }
    }
}
