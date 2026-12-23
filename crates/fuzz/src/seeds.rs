//! The corpus of each target: the repository's own fixtures and a few
//! inputs made here.

use crate::mutate;
use std::io;
use std::path::{Path, PathBuf};

/// The largest fixture taken as a seed: a case should take milliseconds.
const MAX_SEED: u64 = 64 << 10;

/// Reports whether a target takes text rather than bytes.
pub fn is_text(target: &str) -> bool {
    matches!(
        target,
        "lex" | "codec" | "html" | "strict" | "htmldoc" | "xlsxfind" | "link" | "names"
    )
}

/// Inputs to mutate, and tokens to mutate them with.
pub type Seeds = (Vec<Vec<u8>>, &'static [&'static [u8]]);

/// The seeds of a target, in a fixed order, and the tokens to mutate with.
/// Those made at random are made from `seed`.
pub fn load(root: &Path, target: &str, seed: u64) -> io::Result<Seeds> {
    let mut seeds = Vec::new();
    if target == crate::targets::FAULTY {
        return Ok((seeds, &[]));
    }
    let dict = match target {
        "xml" | "scan" | "lex" | "codec" => {
            fixtures(root, &["testdata"], &["xml", "rels"], &mut seeds)?;
            seeds.push(format!("{}{}", "<a>".repeat(510), "</a>".repeat(510)).into_bytes());
            seeds.push(format!("{}{}", "<a>".repeat(513), "</a>".repeat(513)).into_bytes());
            seeds.push(
                b"<a x=\"1\"><b:c xmlns:b=\"u\" b:y='2'/>t&amp;<![CDATA[z]]><!--c--><?p q?></a>"
                    .to_vec(),
            );
            mutate::XML
        }
        "utf16" => {
            let mut plain = Vec::new();
            fixtures(root, &["testdata"], &["xml", "rels"], &mut plain)?;
            plain.push("<?xml version='1.0' encoding='utf-16'?><a>é\u{1F600}</a>".into());
            for (i, b) in plain.iter().enumerate() {
                let text = String::from_utf8_lossy(b);
                let units = std::iter::once(0xFEFF).chain(text.encode_utf16());
                let bytes = [u16::to_le_bytes, u16::to_be_bytes][i % 2];
                seeds.push(units.flat_map(bytes).collect());
            }
            mutate::UTF16
        }
        "html" | "strict" | "htmldoc" => {
            fixtures(
                root,
                &["tools/conformance/docx", "testdata"],
                &["html"],
                &mut seeds,
            )?;
            let list = std::fs::read(root.join("crates/htmlx/testdata/docx-inputs.json"))?;
            let list = gostd::json::parse(&list).map_err(|e| io::Error::other(e.to_string()))?;
            seeds.extend(strings(&list));
            mutate::HTML
        }
        "xlsxfind" => {
            let list = |name| {
                std::fs::read_to_string(root.join("crates/xlsx_read/testdata/find").join(name))
            };
            mutate::searches(seed, &list("cells.txt")?, &list("queries.txt")?, &mut seeds);
            mutate::CELL
        }
        "link" => {
            let links = [
                "https://example.com/a?b=c#d",
                " HtTp://example.com ",
                "mailto:a@example.com",
                "tel:+123",
                "file:///a",
                "C:\\a",
                "\\\\host\\a",
                "javascript:x",
                "a/b:c",
                "http\u{85}:x",
                "#a",
            ];
            seeds.extend(links.map(|s| s.as_bytes().to_vec()));
            mutate::LINK
        }
        "names" => {
            let names = [
                "a",
                "x:a",
                ":a",
                "a:b:c",
                "\u{e9}",
                "1",
                "w:p-r.t_2",
                "xmlns:a",
            ];
            seeds.extend(names.map(|s| s.as_bytes().to_vec()));
            mutate::NAME
        }
        "font" => {
            // Whole, for the glyphs, and the start alone, for the tables.
            for name in ["LiberationSerif-Regular.ttf", "Carlito-Italic.ttf"] {
                let b = std::fs::read(root.join("crates/render_fonts/fonts").join(name))?;
                seeds.push(b[..b.len().min(4096)].to_vec());
                seeds.push(b);
            }
            &[]
        }
        "zip" => {
            fixtures(
                root,
                &["testdata", "tools/conformance/docx"],
                &["docx", "xlsx", "pptx", "vsdx"],
                &mut seeds,
            )?;
            mutate::ZIP
        }
        "inflate" => {
            let mut plain = Vec::new();
            fixtures(root, &["testdata"], &["xml", "md"], &mut plain)?;
            for (i, b) in plain.iter().enumerate() {
                seeds.push(
                    gostd::flate::deflate(b, [-2, -1, 0, 6, 9][i % 5])
                        .map_err(|e| io::Error::other(e.to_string()))?,
                );
            }
            &[]
        }
        "deflate" => {
            fixtures(
                root,
                &["testdata"],
                &["xml", "md", "png", "jpeg", "tsv"],
                &mut seeds,
            )?;
            let long = seeds.concat();
            seeds.push(long[..long.len().min(300_000)].to_vec());
            seeds.push(vec![b'a'; 70_000]);
            &[]
        }
        _ => {
            fixtures(root, &["testdata"], &["png", "jpeg"], &mut seeds)?;
            pictures(&mut seeds);
            &[]
        }
    };
    if seeds.is_empty() {
        return Err(io::Error::other("no seeds: is --root the repository?"));
    }
    Ok((seeds, dict))
}

/// The strings of a JSON array.
fn strings(v: &gostd::json::Value) -> Vec<Vec<u8>> {
    match v {
        gostd::json::Value::Array(a) => a.iter().flat_map(strings).collect(),
        gostd::json::Value::String(s) => vec![s.as_bytes().to_vec()],
        _ => Vec::new(),
    }
}

/// Adds the files under `dirs` with one of the extensions, by path.
fn fixtures(
    root: &Path,
    dirs: &[&str],
    extensions: &[&str],
    out: &mut Vec<Vec<u8>>,
) -> io::Result<()> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut todo: Vec<PathBuf> = dirs.iter().map(|d| root.join(d)).collect();
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let (path, meta) = (entry.path(), entry.metadata()?);
            if meta.is_dir() {
                todo.push(path);
            } else if meta.len() <= MAX_SEED
                && path
                    .extension()
                    .is_some_and(|e| extensions.iter().any(|x| e == *x))
            {
                files.push(path);
            }
        }
    }
    files.sort();
    for f in files {
        out.push(std::fs::read(f)?);
    }
    Ok(())
}

/// Adds small pictures of forms the fixtures lack: a PNG written by the
/// port, and GIFs with and without interlacing and a transparent colour.
fn pictures(out: &mut Vec<Vec<u8>>) {
    let mut m = gostd::image::RGBA::new(gostd::image::rect(0, 0, 13, 9));
    for (i, p) in m.pix.iter_mut().enumerate() {
        *p = if i % 4 == 3 { 255 } else { (i * 7) as u8 };
    }
    if let Ok(b) = gostd::image::png::encode(&m) {
        out.push(b);
    }
    const PIXELS: &[u8] = &[
        0x02, 0x16, 0x8c, 0x2d, 0x99, 0x87, 0x2a, 0x1c, 0xdc, 0x33, 0xa0, 0x02, 0x75, 0xec, 0x95,
        0xfa, 0xa8, 0xde, 0x60, 0x8c, 0x04, 0x91, 0x4c, 0x01, 0x00,
    ];
    for flags in [0x00, 0x40] {
        let mut b =
            b"GIF89a\x0a\x00\x0a\x00\x91\x00\x00\xff\xff\xff\xff\x00\x00\x00\x00\xff\x00\x00\x00"
                .to_vec();
        b.extend_from_slice(
            b"\x21\xf9\x04\x01\x00\x00\x03\x00\x2c\x00\x00\x00\x00\x0a\x00\x0a\x00",
        );
        b.push(flags);
        b.extend_from_slice(PIXELS);
        b.push(0x3b);
        out.push(b);
    }
}
