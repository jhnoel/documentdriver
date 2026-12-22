//! The scaling gate of create: each family costs at most linearly more on
//! an input of four times the units.
use crate::build;

/// png_url is a data: URL of a w by h red PNG.
pub(crate) fn png_url(w: usize, h: usize) -> String {
    let chunk = |kind: &[u8], data: &[u8]| {
        let body = [kind, data].concat();
        [
            &(data.len() as u32).to_be_bytes()[..],
            &body,
            &gostd::hash::crc32(&body).to_be_bytes(),
        ]
        .concat()
    };
    let size = [(w as u32).to_be_bytes(), (h as u32).to_be_bytes()].concat();
    let rows = [vec![0], [255, 0, 0].repeat(w)].concat().repeat(h);
    // One stored deflate block in a zlib stream.
    let len = rows.len() as u16;
    let (a, b) = rows.iter().fold((1u32, 0u32), |(a, b), &x| {
        ((a + u32::from(x)) % 65521, (b + a + u32::from(x)) % 65521)
    });
    let stream = [
        &[0x78, 1, 1][..],
        &len.to_le_bytes(),
        &(!len).to_le_bytes(),
        &rows,
        &(b << 16 | a).to_be_bytes(),
    ]
    .concat();
    let png = [
        b"\x89PNG\r\n\x1a\n".to_vec(),
        chunk(b"IHDR", &[&size[..], &[8, 2, 0, 0, 0]].concat()),
        chunk(b"IDAT", &stream),
        chunk(b"IEND", b""),
    ]
    .concat();
    format!(
        "data:image/png;base64,{}",
        gostd::base64::STD_ENCODING.encode_to_string(&png)
    )
}

#[test]
fn families() {
    let paragraph = |i: usize| {
        let heading = if i % 50 == 1 {
            format!("<h2>Section {i}</h2>\n")
        } else {
            String::new()
        };
        format!(
            "{heading}<p>Paragraph {i} has <b>bold</b>, <i>italic</i> and <a href=\"https://example.com/{i}\">a link</a> in ordinary text.</p>\n"
        )
    };
    let table = |i: usize| {
        format!(
            "<table style=\"width:100%;\"><tr><td colspan=\"2\" style=\"background-color:#EEEEEE;\">Table {i}</td></tr><tr><td rowspan=\"2\">a</td><td><b>b</b></td></tr><tr><td>c</td></tr></table>\n"
        )
    };
    let list =
        |i: usize| format!("<ol><li>item {i}<ul><li>nested</li></ul></li><li>two</li></ol>\n");
    // Distinct images (each its own media part), and one repeated.
    let image = |i: usize| {
        format!(
            "<p><img src=\"{}\" alt=\"{i}\"> <img src=\"{}\"></p>\n",
            png_url(1 + i % 97, 1 + i / 97),
            png_url(2, 2)
        )
    };
    let families: [(&str, usize, &dyn Fn(usize) -> String); 4] = [
        ("paragraphs", 1, &paragraph),
        ("tables", 4, &table),
        ("lists", 4, &list),
        ("images", 4, &image),
    ];
    for (name, per, unit) in families {
        let name = format!("docx create {name}");
        let setup = |n: usize| -> gostd::Result<Box<dyn Fn() -> gostd::Result<()>>> {
            let html: String = (0..n / per).map(unit).collect();
            Ok(Box::new(move || build(&html).map(drop)))
        };
        laws::scales("scaling_test::families", &name, &setup);
        laws::time_scales("scaling_test::families", &name, &setup);
    }
}
