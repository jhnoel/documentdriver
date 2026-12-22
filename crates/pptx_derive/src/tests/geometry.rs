use super::*;

#[test]
fn guide_operators() {
    let g = new_guides(200.0, 100.0, &[], &[], &[]).unwrap();
    for (f, want) in [
        ("*/ w 3 4", 150.0),
        ("+- w h 50", 250.0),
        ("+/ w h 3", 100.0),
        ("?: 1 w h", 200.0),
        ("?: 0 w h", 100.0),
        ("?: -1 w h", 100.0),
        ("abs -7", 7.0),
        ("at2 1 1", 2700000.0),
        ("cat2 10 3 4", 6.0),
        ("sat2 10 3 4", 8.0),
        ("cos 10 cd4", 0.0),
        ("sin 10 cd4", 10.0),
        ("tan 10 cd8", 10.0),
        ("max w h", 200.0),
        ("min w h", 100.0),
        ("mod 3 4 12", 13.0),
        ("pin 0 150 100", 100.0),
        ("pin 0 -5 100", 0.0),
        ("pin 0 50 100", 50.0),
        ("sqrt 144", 12.0),
        ("val 7", 7.0),
        ("val ss", 100.0),
        ("val ls", 200.0),
        ("val ssd8", 12.5),
        ("val wd32", 6.25),
        ("val hd10", 10.0),
        ("val 3cd4", 16200000.0),
        ("val cd3", 7200000.0),
        ("*/ hc vc 1", 5000.0),
    ] {
        let got = g.eval(f).unwrap();
        assert!(near(got, want), "{f} = {got}, want {want}");
    }

    for (bad, want) in [
        ("", "empty formula"),
        ("foo 1", "unknown operator \"foo\""),
        ("*/ 1 2", "\"*/ 1 2\": want 3 arguments"),
        ("*/ 1 2 0", "\"*/ 1 2 0\": division by zero"),
        ("val nosuch", "unknown guide \"nosuch\""),
        ("max nan w", "unknown guide \"nan\""),
        ("val -inf", "unknown guide \"-inf\""),
        ("sqrt -1", "\"sqrt -1\": square root of negative"),
    ] {
        assert_eq!(g.eval(bad).unwrap_err().to_string(), want);
    }
}

/// The table is looked up by binary search.
#[test]
fn presets_are_sorted() {
    assert!(PRESET_TABLE.is_sorted_by(|a, b| a.0 < b.0));
}

/// The sites of a preset on the slide.
fn sites_of(prst: &str, adj: &[Adjust], x: Xfrm) -> Vec<Site> {
    preset_sites(prst, adj, x.w, x.h, place(x, root()).unwrap().m).unwrap()
}

#[test]
fn preset_sites_rect() {
    // rect: 0 top, 1 left, 2 bottom, 3 right (presetShapeDefinitions.xml).
    let mut x = xf(100.0, 100.0, 100.0, 50.0);
    let s = sites_of("rect", &[], x);
    let want = [
        (150.0, 100.0),
        (100.0, 125.0),
        (150.0, 150.0),
        (200.0, 125.0),
    ];
    assert_eq!(s.len(), 4);
    for (s, w) in s.iter().zip(want) {
        assert!(pt_near(s.pt, w.0, w.1), "{s:?}, want {w:?}");
    }
    assert_eq!((s[0].ang, s[3].ang), (270.0, 0.0));
    // Centre (150,125); the top site (0,-25) rotates to (25,0).
    x.rot = 90.0;
    let s = sites_of("rect", &[], x);
    assert!(pt_near(s[0].pt, 175.0, 125.0) && s[0].ang == 0.0);
    (x.rot, x.flip_h) = (0.0, true);
    let s = sites_of("rect", &[], x);
    assert!(pt_near(s[1].pt, 200.0, 125.0) && pt_near(s[3].pt, 100.0, 125.0));
}

#[test]
fn preset_sites_ellipse() {
    // Eight sites starting at the top, then the top-left diagonal.
    let s = sites_of("ellipse", &[], xf(0.0, 0.0, 200.0, 100.0));
    assert_eq!(s.len(), 8);
    let (sn, c) = geom::sin_cos_deg(45.0);
    assert!(pt_near(s[0].pt, 100.0, 0.0) && pt_near(s[2].pt, 0.0, 50.0));
    assert!(pt_near(s[1].pt, 100.0 - 100.0 * sn, 50.0 - 50.0 * c));
}

#[test]
fn preset_sites_adjust() {
    // can: site 0 is the top of the front face at y2 = 2 * ss * a / 200000.
    let x = xf(0.0, 0.0, 100.0, 200.0);
    assert!(pt_near(sites_of("can", &[], x)[0].pt, 50.0, 25.0)); // adj 25000 on ss 100
    assert!(pt_near(
        sites_of("can", &adj("adj", "val 50000"), x)[0].pt,
        50.0,
        50.0
    ));
    // Pinned to maxAdj = 50000 * h / ss = 100000.
    assert!(pt_near(
        sites_of("can", &adj("adj", "val 900000"), x)[0].pt,
        50.0,
        100.0
    ));
}

/// Every tabulated preset evaluates at an ordinary size, and the table has
/// the presets the design calls for.
#[test]
fn preset_sites_table() {
    for p in site_presets() {
        preset_sites(&p, &[], 100.0 * PT, 60.0 * PT, identity()).unwrap();
    }
    for p in "rect roundRect ellipse diamond triangle parallelogram hexagon can flowChartProcess flowChartDecision \
              flowChartTerminator flowChartDocument flowChartMagneticDisk"
        .split_whitespace()
    {
        assert!(has_site_table(p), "{p}");
    }
    assert!(
        preset_sites("star5", &[], 1.0, 1.0, identity())
            .unwrap_err()
            .is(&err_no_site_table())
    );
}

#[test]
fn custom_geometry_sites() {
    let c = CustomGeom {
        gd: adj("x1", "*/ w 1 4"),
        cxn: vec![
            ["0", "x1", "0"].map(String::from),
            ["cd4", "r", "b"].map(String::from),
        ],
        ..Default::default()
    };
    let s = custom_sites(&c, 400.0, 100.0, geom::translate(10.0, 20.0)).unwrap();
    assert_eq!(
        (s[0].pt, s[1].pt, s[1].ang),
        (Pt { x: 110.0, y: 20.0 }, Pt { x: 410.0, y: 120.0 }, 90.0)
    );
}

#[test]
fn stale_glue_and_frame() {
    let o = Pt::default();
    assert_eq!(
        stale_glue(
            o,
            Pt {
                x: 0.4 * PT,
                y: 0.0
            }
        ),
        None
    );
    assert!(near(
        stale_glue(
            o,
            Pt {
                x: 3.0 * PT,
                y: 4.0 * PT
            }
        )
        .unwrap(),
        5.0 * PT
    ));
    let g = GroupXfrm {
        xfrm: xf(0.0, 0.0, 50.0, 50.0),
        ch_w: 100.0 * PT,
        ch_h: 100.0 * PT,
        ..Default::default()
    };
    assert_eq!(outside_frame(xf(10.0, 10.0, 80.0, 80.0), g), 0.0);
    assert!(near(outside_frame(xf(90.0, 0.0, 20.0, 10.0), g), 5.0 * PT));
    // A child at 270 degrees is bounded by its exchanged extents.
    let mut r = xf(30.0, -20.0, 40.0, 140.0);
    r.rot = 270.0;
    let b = bounds_box(r);
    assert!(
        near(b.x, -20.0 * PT) && near(b.y, 30.0 * PT) && near(b.w, 140.0 * PT),
        "{b:?}"
    );
    r.rot = 10.0;
    assert!(near(bounds_box(r).w, 40.0 * PT));
}
