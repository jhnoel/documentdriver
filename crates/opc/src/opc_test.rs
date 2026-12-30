use crate::testdeck_test::{all, minimal, quirky};
use crate::util_test::*;
use crate::*;
use std::fs;

#[test]
fn fixture_round_trip() {
    for (name, path) in all() {
        let p = must_open(&path);
        assert!(round_trip_all(&p) >= 8, "{name}");
        assert!(
            !p.modified().unwrap(),
            "{name}: modified after parsing only"
        );
    }
}

#[test]
fn set_attr_changes_only_that_attribute() {
    for (name, path) in all() {
        let (before, comment) = raw_entries(&path);
        let p = must_open(&path);
        let orig = p.part(SLIDE1).unwrap().original().unwrap();
        let old = set_off(&p, SLIDE1, "123456");
        p.save().unwrap();
        let (after, comment2) = raw_entries(&path);
        assert_eq!(comment, comment2);
        assert_eq!(before.len(), after.len());
        for (b, a) in before.iter().zip(&after) {
            assert_eq!(b.name(), a.name(), "member order changed");
            if format!("/{}", b.name()) == SLIDE1 {
                continue;
            }
            assert_eq!(b.stored(), a.stored(), "{name}: untouched member changed");
            if name == "minimal" {
                assert_eq!(b.local, a.local, "untouched member's local header changed");
            }
        }
        // The slide differs exactly in that attribute value.
        let got = must_open(&path).part(SLIDE1).unwrap().bytes().unwrap();
        let orig = String::from_utf8(orig).unwrap();
        let i = orig
            .find(&format!("x=\"{old}\""))
            .or_else(|| orig.find(&format!("x='{old}'")))
            .unwrap();
        let want = format!("{}123456{}", &orig[..i + 3], &orig[i + 3 + old.len()..]);
        assert_eq!(String::from_utf8(got).unwrap(), want, "{name}");
    }
}

#[test]
fn modified_member_keeps_header() {
    let path = minimal();
    let (before, _) = raw_entries(&path);
    let p = must_open(&path);
    set_off(&p, SLIDE1, "1");
    p.save().unwrap();
    let (after, _) = raw_entries(&path);
    let slide = |es: Vec<RawEntry>| {
        es.into_iter()
            .find(|e| format!("/{}", e.name()) == SLIDE1)
            .unwrap()
            .hdr
    };
    let (b, a) = (slide(before), slide(after));
    assert_eq!(
        (
            b.method,
            b.modified_date,
            b.modified_time,
            b.flags,
            b.creator_version,
            b.extra
        ),
        (
            a.method,
            a.modified_date,
            a.modified_time,
            a.flags,
            a.creator_version,
            a.extra
        )
    );
}

#[test]
fn no_op_save_writes_nothing() {
    type Edit = fn(&Package);
    let cases: [(&str, Edit); 5] = [
        ("nothing", |_| {}),
        ("parse everything", |p| assert!(round_trip_all(p) >= 8)),
        ("set unchanged value", |p| {
            let old = set_off(p, SLIDE1, "1");
            set_off(p, SLIDE1, &old);
        }),
        ("set unchanged bytes", |p| {
            let pt = p.part(SLIDE1).unwrap();
            pt.set_bytes(&pt.original().unwrap());
        }),
        ("insert then remove", |p| {
            let ct = p.content_types().unwrap();
            ct.set_override("/x.xml", "application/x").unwrap();
            assert!(ct.remove_override("/x.xml"));
        }),
    ];
    for (name, edit) in cases {
        let path = minimal();
        age_file(&path);
        let s = snap(&path);
        let p = must_open(&path);
        edit(&p);
        assert!(!p.modified().unwrap(), "{name}: package reports modified");
        p.save().unwrap();
        assert_untouched(&path, &s);
    }
}

#[test]
fn malformed_edit_writes_nothing() {
    let path = minimal();
    age_file(&path);
    let s = snap(&path);
    let p = must_open(&path);
    set_off(&p, SLIDE1, "42"); // a valid edit in the same save
    p.part("/ppt/presentation.xml")
        .unwrap()
        .set_bytes(b"<p:presentation><unclosed></p:presentation>");
    let err = p.save().unwrap_err();
    assert!(err.to_string().contains("not well formed"), "{err}");
    assert_untouched(&path, &s);
}

#[test]
fn failure_after_write_leaves_no_temp_file() {
    let path = minimal();
    age_file(&path);
    let s = snap(&path);
    let p = must_open(&path);
    set_off(&p, SLIDE1, "42");
    let saw = std::rc::Rc::new(std::cell::Cell::new(false));
    let (saw2, path2) = (saw.clone(), path.clone());
    let _f = Fault(set_fault_hook(std::rc::Rc::new(move |stage, tmp| {
        if stage != STAGE_RENAME {
            return Ok(());
        }
        saw2.set(fs::metadata(tmp).is_ok() && gostd::path::dir(tmp) == gostd::path::dir(&path2));
        gostd::bail!("injected failure before rename")
    })));
    p.save().unwrap_err();
    assert!(
        saw.get(),
        "temporary file was not written next to the target"
    );
    assert_untouched(&path, &s);
}

#[test]
fn save_refuses_file_changed_on_disk() {
    let path = minimal();
    let p = must_open(&path);
    set_off(&p, SLIDE1, "42");
    fs::write(&path, "someone else's bytes").unwrap();
    assert!(p.save().unwrap_err().is(&err_changed_on_disk()));
    assert_eq!(fs::read(&path).unwrap(), b"someone else's bytes");
}

#[test]
fn next_relationship_id() {
    let path = minimal();
    let p = must_open(&path);
    let rels = p.rels(SLIDE1).unwrap();
    assert_eq!(rels.next_id(), "rId3");
    let image = rels.all()[1].type_.clone();
    assert_eq!(
        rels.add(&image, "../media/image1.png", false).unwrap(),
        "rId3"
    );
    assert_eq!(
        rels.add("http://example.com/rel", "https://example.com/a?b&c", true)
            .unwrap(),
        "rId4"
    );
    let orig = String::from_utf8(p.part(&rels.name()).unwrap().original().unwrap()).unwrap();
    p.save().unwrap();
    let p2 = must_open(&path);
    let got = p2.part(&rels.name()).unwrap().bytes().unwrap();
    let added = format!(
        r#"<Relationship Id="rId3" Type="{image}" Target="../media/image1.png"/><Relationship Id="rId4" Type="http://example.com/rel" Target="https://example.com/a?b&amp;c" TargetMode="External"/></Relationships>"#
    );
    assert_eq!(
        String::from_utf8(got).unwrap(),
        orig.replacen("</Relationships>", &added, 1)
    );
    let r2 = p2.rels(SLIDE1).unwrap();
    let rel = r2.get("rId4").unwrap();
    assert!(rel.external() && rel.target == "https://example.com/a?b&c");
    assert_eq!(
        r2.target_part(&r2.all()[0]).unwrap(),
        "/ppt/slideLayouts/slideLayout1.xml"
    );
}

#[test]
fn next_id_skips_gaps_and_odd_ids() {
    let p = must_open(&minimal());
    let rels = p.rels(SLIDE1).unwrap();
    assert!(rels.remove("rId1"));
    rels.add("t", "x", true).unwrap(); // max(rId2)+1 = rId3; rId1 is not reused
    assert!(rels.get("rId1").is_none());
    assert!(rels.get("rId3").is_some());
}

#[test]
fn add_part_adds_override_through_tree() {
    let path = minimal();
    let p = must_open(&path);
    let ct = p.content_types().unwrap();
    let slide_type = ct.lookup(SLIDE1).unwrap();
    let orig = String::from_utf8(p.part(CONTENT_TYPES_NAME).unwrap().original().unwrap()).unwrap();
    let slide = p.part(SLIDE1).unwrap().original().unwrap();
    p.add_part("/ppt/slides/slide2.xml", &slide, &slide_type)
        .unwrap();
    // A PNG needs no override: the Default for png already says image/png.
    p.add_part(
        "/ppt/media/image2.png",
        b"not really a png",
        &ct.default("png").unwrap(),
    )
    .unwrap();
    p.save().unwrap();
    let p2 = must_open(&path);
    let got = p2.part(CONTENT_TYPES_NAME).unwrap().bytes().unwrap();
    let last = r#"<Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#;
    let new = format!(
        r#"{last}<Override PartName="/ppt/slides/slide2.xml" ContentType="{slide_type}"/>"#
    );
    assert!(orig.contains(last));
    assert_eq!(
        String::from_utf8(got).unwrap(),
        orig.replacen(last, &new, 1)
    );
    let names = p2.names();
    assert_eq!(
        names[names.len() - 2..],
        ["/ppt/slides/slide2.xml", "/ppt/media/image2.png"]
    );
    assert_eq!(
        p2.content_types().unwrap().lookup("/ppt/slides/slide2.xml"),
        Some(slide_type)
    );
}

#[test]
fn rels_part_created_on_first_add() {
    let path = minimal();
    let p = must_open(&path);
    let rels = p.rels("/ppt/theme/theme1.xml").unwrap();
    assert!(rels.all().is_empty() && !p.has(&rels.name()));
    rels.add("http://example.com/t", "../media/image1.png", false)
        .unwrap();
    p.save().unwrap();
    let p2 = must_open(&path);
    let pt = p2.part("/ppt/theme/_rels/theme1.xml.rels").unwrap();
    let want = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        "\n",
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rId1" Type="http://example.com/t" Target="../media/image1.png"/></Relationships>"#
    );
    assert_eq!(String::from_utf8(pt.bytes().unwrap()).unwrap(), want);
    let typ = p2.content_types().unwrap().lookup(&pt.name());
    assert_eq!(
        typ.as_deref(),
        Some("application/vnd.openxmlformats-package.relationships+xml")
    );
}

#[test]
fn delete_part() {
    let path = minimal();
    let p = must_open(&path);
    p.delete_part("/ppt/theme/theme1.xml").unwrap();
    p.save().unwrap();
    let p2 = must_open(&path);
    assert!(!p2.has("/ppt/theme/theme1.xml"));
    assert!(
        p2.content_types()
            .unwrap()
            .override_("/ppt/theme/theme1.xml")
            .is_none()
    );
}

#[test]
fn part_lookup_is_case_insensitive() {
    let p = must_open(&minimal());
    assert!(p.has("/PPT/Slides/Slide1.XML") && p.has("ppt/slides/slide1.xml"));
    assert!(p.part("/nope.xml").err().unwrap().is(&err_no_part()));
}

/// Members are read lazily and never validated unless touched: a member
/// with corrupt data survives an edit elsewhere byte for byte.
#[test]
fn untouched_corrupt_member_is_copied() {
    let path = minimal();
    let png = raw_entries(&path)
        .0
        .into_iter()
        .find(|e| e.name().ends_with(".png"))
        .unwrap();
    // Flip a byte inside the stored PNG data; its CRC no longer matches.
    let mut file = fs::read(&path).unwrap();
    let i = index(&file, &png.raw);
    file[i + png.raw.len() / 2] ^= 0xFF;
    fs::write(&path, file).unwrap();
    let find = |path: &str| {
        raw_entries(path)
            .0
            .into_iter()
            .find(|e| e.name().ends_with(".png"))
            .unwrap()
    };
    let before = find(&path);
    let p = must_open(&path);
    set_off(&p, SLIDE1, "7");
    p.save().unwrap();
    assert_eq!(before.stored(), find(&path).stored());
    must_open(&path)
        .part("/ppt/media/image1.png")
        .unwrap()
        .bytes()
        .unwrap_err();
}

#[test]
fn save_as() {
    let path = quirky();
    let s = snap(&path);
    let p = must_open(&path);
    let dst = temp_dir() + "/copy.pptx";
    p.save_as(&dst).unwrap();
    assert!(
        fs::read(&dst).unwrap() == s.data,
        "no-op SaveAs is not a byte copy"
    );
    set_off(&p, SLIDE1, "9");
    let dst = temp_dir() + "/edited.pptx";
    p.save_as(&dst).unwrap();
    assert_untouched(&path, &s);
    assert!(round_trip_all(&must_open(&dst)) > 0);
}

#[test]
fn saved_digest() {
    let path = quirky();
    let sum = |path: &str| Some(gostd::hash::sha256(&fs::read(path).unwrap()));
    let p = must_open(&path);
    p.save_as(&(temp_dir() + "/first.pptx")).unwrap();
    assert_eq!(p.saved_digest(), None, "nobody asked");
    p.hash_saves();
    let dst = temp_dir() + "/copy.pptx";
    p.save_as(&dst).unwrap();
    assert_eq!(p.saved_digest(), sum(&dst), "a copy");
    set_off(&p, SLIDE1, "9");
    p.save_as(&dst).unwrap();
    assert_eq!(p.saved_digest(), sum(&dst), "an edit");
    assert!(p.save_as("/nonexistent/x.pptx").is_err());
    assert_eq!(p.saved_digest(), None, "a save that failed");
    p.save_and_close().unwrap();
    assert_eq!(p.saved_digest(), sum(&path), "in place");
}

#[test]
fn save_reopens() {
    let path = minimal();
    let p = must_open(&path);
    set_off(&p, SLIDE1, "1");
    p.save().unwrap();
    assert!(!p.modified().unwrap(), "modified after save");
    set_off(&p, SLIDE1, "2");
    p.save().unwrap();
    let b = must_open(&path).part(SLIDE1).unwrap().bytes().unwrap();
    index(&b, br#"<a:off x="2" y="1828800"/>"#);
}

#[test]
fn open_bytes_reads_like_open() {
    for (_, path) in all() {
        let p = open_mem(&fs::read(&path).unwrap());
        assert_eq!(p.names(), must_open(&path).names());
        assert!(round_trip_all(&p) >= 8);
    }
    assert!(open_bytes(b"not a zip", Limits::default()).is_err());
}

#[test]
fn open_bytes_cannot_save() {
    let p = open_mem(&plain_zip(&[("a.xml", b"", gostd::zip::DEFLATE)]));
    for err in [p.save(), p.save_as("out.zip"), p.save_and_close()] {
        assert!(err.unwrap_err().is(&err_in_memory()));
    }
    let sealed = p.seal().unwrap();
    assert!(!sealed.changed());
    let err = p.commit_sealed(&sealed, "out.zip").unwrap_err();
    assert!(err.is(&err_in_memory()));
}

/// The same edit gives the same bytes, however often it is saved.
#[test]
fn output_is_deterministic() {
    let path = quirky();
    let edited = || {
        let p = must_open(&path);
        set_off(&p, SLIDE1, "5");
        p.add_part("/ppt/x.xml", b"<x/>", "application/xml")
            .unwrap();
        p.seal().unwrap().shared()
    };
    assert!(edited() == edited());
}

/// The text of a part that is not UTF-8 fails to parse as its bytes do.
#[test]
fn original_string_masks_bad_bytes() {
    let body = b"<a>\n<b c=\"\xff\xc3\">\xe9</b></a>";
    let p = crate::open(&crate::limits_test::zip_file(&[(
        "a.xml",
        body,
        gostd::zip::DEFLATE,
    )]))
    .unwrap();
    let pt = p.part("a.xml").unwrap();
    let s = pt.original_string().unwrap().unwrap();
    assert_eq!(s, "<a>\n<b c=\"\u{1}\u{1}\">\u{1}</b></a>");
    let message = |r: gostd::Result<()>| r.unwrap_err().to_string();
    assert_eq!(
        message(ooxml_tree::check(s.as_bytes())),
        message(ooxml_tree::check(body))
    );
    assert_eq!(pt.original().unwrap(), body);
    assert!(std::ptr::eq(pt.original_string().unwrap().unwrap(), s));
    // The text is for reading: no patch over it is taken, no tree has it.
    for patch in [ooxml_splice::new(s), ooxml_splice::new_well_formed(s)] {
        patch.replace(0, 0, "<!--x-->").unwrap();
        assert!(
            pt.set_patch(&patch)
                .unwrap_err()
                .to_string()
                .contains("not over the part's original")
        );
    }
    assert!(pt.tree().is_err());
    assert_eq!(pt.bytes().unwrap(), body);
}

/// A package is freed once its last user drops it, after its parts and
/// relationships were read and edited and it was saved, and a Rels keeps
/// its package open.
#[test]
fn dropped_package_is_freed() {
    let before = live_packages();
    let path = minimal();
    let p = must_open(&path);
    let weak = std::rc::Rc::downgrade(&p);
    assert!(round_trip_all(&p) > 0);
    p.content_types().unwrap();
    let rels = p.rels(SLIDE1).unwrap();
    rels.add("t", "x", true).unwrap();
    // Every Rels of one source sees the same relationships.
    assert_eq!(p.rels(SLIDE1).unwrap().all(), rels.all());
    p.save().unwrap();
    drop(rels);
    let rels = p.rels(SLIDE1).unwrap();
    drop(p);
    assert!(weak.upgrade().is_some());
    assert_eq!(rels.add("t", "y", true).unwrap(), "rId4");
    drop(rels);
    assert!(weak.upgrade().is_none());
    assert_eq!(live_packages(), before);
}

/// A text is kept once, and another of the same length and checksum is not
/// taken for it.
#[test]
fn equal_texts_are_kept_once() {
    let a = keep_text("one text".into(), 7);
    assert!(std::ptr::eq(a, keep_text("one text".into(), 7)));
    assert_eq!(keep_text("two text".into(), 7), "two text");
    assert_eq!(a, "one text");
}

/// OriginalRc shares the package's cached text, and the text goes with the
/// last user of it once the part is forgotten or its contents are dropped.
#[test]
fn original_rc_is_shared_and_freed() {
    let shared = |pt: &Part| match pt.original_rc().unwrap().unwrap() {
        ooxml_splice::Text::Shared(s, all) => {
            assert_eq!(all, 0..s.len());
            s
        }
        text => panic!("{text:?} is not shared"),
    };
    let p = must_open(&minimal());
    let pt = p.part(SLIDE1).unwrap();
    let (a, b) = (shared(&pt), shared(&pt));
    assert!(std::rc::Rc::ptr_eq(&a, &b));
    assert_eq!(a.as_bytes(), pt.original().unwrap());
    assert_eq!(pt.original_shared().unwrap().unwrap().text().unwrap(), *a);
    let weak = std::rc::Rc::downgrade(&a);
    drop((a, b));
    assert!(weak.upgrade().is_some(), "the package keeps it");
    assert!(pt.forget());
    assert!(weak.upgrade().is_none());
    let weak = std::rc::Rc::downgrade(&shared(&pt));
    p.drop_contents();
    assert!(weak.upgrade().is_none());

    // Text a tree holds is given as it is.
    let p = must_open(&minimal());
    let pt = p.part(SLIDE1).unwrap();
    pt.tree().unwrap();
    assert!(matches!(
        pt.original_rc().unwrap(),
        Some(ooxml_splice::Text::Static(_))
    ));
    // An added part has none, and bytes that are not text give what
    // OriginalString gives.
    let added = p.add_part("/x.xml", b"<x/>", "").unwrap();
    assert!(added.original_rc().unwrap().is_none());
    let p = open_mem(&plain_zip(&[
        ("[Content_Types].xml", b"<Types/>", gostd::zip::STORE),
        ("bad.xml", b"<x>\xff</x>", gostd::zip::STORE),
    ]));
    let bad = p.part("/bad.xml").unwrap();
    let want = bad.original_string().unwrap().unwrap();
    assert!(
        matches!(bad.original_rc().unwrap(), Some(ooxml_splice::Text::Static(s)) if std::ptr::eq(s, want))
    );
}

/// A file that shrinks while the package is open gives errors, or what was
/// read before; a save never writes from it.
#[test]
fn file_shrinks_while_open() {
    let path = minimal();
    let size = fs::metadata(&path).unwrap().len();
    let dst = temp_file("out.pptx", b"before");
    for keep in [0, 1, size / 3, size - 1] {
        let path = minimal();
        let p = must_open(&path);
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(keep)
            .unwrap();
        let mut failed = 0;
        for name in p.names() {
            let pt = p.part(&name).unwrap();
            failed +=
                usize::from(pt.bytes().is_err() || pt.write_to(&mut std::io::sink()).is_err());
        }
        // Only the directory's end, which was read at open, is lost.
        assert_eq!(failed > 0, keep < size - 1, "{keep} of {size} bytes");
        if keep == 0 {
            assert!(p.part(SLIDE1).unwrap().tree().is_err());
        }
        let p = must_open(&minimal());
        set_off(&p, SLIDE1, "42");
        fs::OpenOptions::new()
            .write(true)
            .open(p.path())
            .unwrap()
            .set_len(keep)
            .unwrap();
        assert!(p.save().unwrap_err().is(&err_changed_on_disk()));
        if keep < size - 1 {
            p.save_as(&dst).unwrap_err();
            assert_eq!(fs::read(&dst).unwrap(), b"before");
        }
    }
}

/// A member whose data runs past the end of the archive is not copied: not a
/// part, not a second entry of a part, and not one whose zip64 field goes.
#[test]
fn a_cut_member_is_not_copied() {
    let zip64 = [1, 0, 16, 0, 5, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0];
    for (last, extra) in [("b.xml", &[][..]), ("a.xml", &[]), ("b.xml", &zip64)] {
        let mut zw = gostd::zip::Writer::new(Vec::new());
        for (name, extra) in [("a.xml", &[][..]), (last, extra)] {
            let h = gostd::zip::FileHeader {
                name: name.into(),
                extra: extra.to_vec(),
                ..Default::default()
            };
            zw.create_header(h).unwrap();
            std::io::Write::write_all(&mut zw, b"<some>content</some>").unwrap();
        }
        zw.close().unwrap();
        let whole = zw.into_inner();
        let save = |b: &[u8]| open_mem(b).write_zip(&mut Vec::new());
        save(&whole).unwrap();
        // The last local header puts its data 4 bytes before the end.
        let at = whole.windows(4).rposition(|w| w == b"PK\x03\x04").unwrap();
        let mut cut = whole.clone();
        let skip = (whole.len() - 4 - at - 30 - extra.len()) as u16;
        cut[at + 26..at + 28].copy_from_slice(&skip.to_le_bytes());
        let e = save(&cut).unwrap_err();
        let name = e.with_as(|e: &PartError| e.name.clone());
        assert_eq!(name.as_deref(), Some(&*format!("/{last}")), "{e}");
    }
}

/// A folder's entry whose local header is damaged stops a save as a part's
/// does, and the error names it.
#[test]
fn a_damaged_folder_is_named() {
    let mut data = with_a_folder();
    let save = |b: &[u8]| open_mem(b).write_zip(&mut Vec::new());
    save(&data).unwrap();
    let at = data.windows(4).rposition(|w| w == b"PK\x03\x04").unwrap();
    data[at] = b'X';
    let e = save(&data).unwrap_err();
    let name = e.with_as(|e: &PartError| e.name.clone());
    assert_eq!(name.as_deref(), Some("/junk/"), "{e}");
}

/// A zip of a part and, last, the entry of the folder junk/.
fn with_a_folder() -> Vec<u8> {
    let mut zw = gostd::zip::Writer::new(Vec::new());
    for name in ["a.xml", "junk/"] {
        let h = gostd::zip::FileHeader {
            name: name.into(),
            ..Default::default()
        };
        zw.create_header(h).unwrap();
    }
    zw.close().unwrap();
    zw.into_inner()
}
