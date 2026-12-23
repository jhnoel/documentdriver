//! The pages of a drawing opened once read as those of one opened for each.
use crate::testdrawing::fixture;
use vsdx_read::Options;

/// A page read from a drawing opened once, after its other pages, is what
/// page gives; only notes on masters and styles that other pages use may be
/// added. It holds as well for a drawing opened again before each page.
#[test]
fn pages_read_as_page() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/vsdx");
    let mut read = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if !name.starts_with('v') {
            continue;
        }
        let input = std::fs::read(&fixture(&name).path).unwrap();
        let Ok(sum) = vsdx_read::document(&input, "") else {
            continue;
        };
        let mut pages = vsdx_read::open_pages(&input).unwrap();
        let mut addrs = vec!["page999", "x"];
        addrs.extend(sum.pages.iter().map(|p| p.id.as_str()));
        addrs.extend(sum.masters.iter().map(|m| m.id.as_str()));
        let opts = Options {
            detail: "full".into(),
            ..Default::default()
        };
        let shown = |res: gostd::Result<Vec<u8>>| match res {
            Ok(b) => {
                let text = String::from_utf8(b).unwrap();
                text.split_once("\"notes\":").unwrap().0.to_string()
            }
            Err(err) => err.to_string(),
        };
        for keep in [pages.keep, 0] {
            pages.keep = keep;
            for a in &addrs {
                let want = shown(vsdx_read::page(&input, "", a, &opts));
                let got = pages.page("", a, &opts);
                assert!(keep > 0 || got.is_err() || pages.read == 0, "{name} {a}");
                assert_eq!(shown(got), want, "{name} {a}");
                read += 1;
            }
        }
    }
    assert!(read >= 100, "only {read} pages read");
}
