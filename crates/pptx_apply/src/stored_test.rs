//! Values a file stores outside what a plan may set: sent back as read shows
//! them they are taken and write nothing, and a new one is refused.
use crate::deck_test as decks;
use crate::laws_set_test::json;
use crate::laws_slide_test::apply_fixed;
use crate::laws_test::{read_raw, text};

/// set applies object.set of field with value at addr in the deck at path,
/// and returns whether the deck's bytes changed, or the error.
fn set(path: &str, addr: &str, field: &str, value: &str) -> Result<bool, String> {
    let before = std::fs::read(path).unwrap();
    let op = format!(r#"{{"op":"object.set","at":"{addr}","{field}":{value}}}"#);
    apply_fixed(path, path, &[op]).map_err(|e| e.to_string())?;
    Ok(before != std::fs::read(path).unwrap())
}

/// A negative line width the file stores is kept, alone and beside a change
/// of another field; a new one is refused.
#[test]
fn negative_line_width() {
    let held = decks::shape(2, "Title").replace(
        "</a:prstGeom>",
        r#"</a:prstGeom><a:ln w="-12700"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln>"#,
    );
    let path = decks::deck(&decks::slide(&[held, decks::shape(3, "Other")]));
    let line = json(&read_raw(&path).unwrap()[0].objects[0], "line");
    assert!(line.contains(r#""width":-1"#), "{line}");
    assert_eq!(set(&path, "slide1/s2", "line", &line), Ok(false));
    assert_eq!(
        set(&path, "slide1/s2", "line", r#"{"width":-1}"#),
        Ok(false)
    );
    for (addr, width) in [("slide1/s2", "-2"), ("slide1/s3", "-1")] {
        let err = set(&path, addr, "line", &format!(r#"{{"width":{width}}}"#)).unwrap_err();
        let want = format!("line.width: {width} is not from 0 to 1584");
        assert!(err.contains(&want), "{err}");
    }
}

/// Two opposite sides of crop or fill_rect are less than 100 percent
/// together, unless the picture holds them so; a side may be negative.
#[test]
fn room_between_sides() {
    let part = "ppt/slides/slide2.xml";
    let stored = r#"<a:srcRect l="60000" r="50000"/><a:stretch>"#;
    let path = decks::slides_with(&[(part, "<a:stretch>", stored)]);
    let slide = &read_raw(&path).unwrap()[1];
    let mut pictures = slide
        .objects
        .iter()
        .filter(|o| text(o, "kind") == "picture");
    let picture = pictures.next_back().unwrap();
    let addr = text(picture, "id");
    let crop = json(picture, "crop");
    assert!(crop.contains(r#""left":60"#), "{crop}");
    assert_eq!(set(&path, &addr, "crop", &crop), Ok(false));
    for (field, value, want) in [
        ("crop", r#"{"left":70}"#, "left and right are 120 percent"),
        (
            "crop",
            r#"{"top":50,"bottom":50}"#,
            "top and bottom are 100 percent",
        ),
        (
            "fill_rect",
            r#"{"left":99,"right":1}"#,
            "left and right are 100 percent",
        ),
    ] {
        let err = set(&path, &addr, field, value).unwrap_err();
        let want = format!("{field}: {want} together; want less than 100");
        assert!(err.contains(&want), "{err}");
    }
    // The other pair changes beside the one held.
    assert_eq!(
        set(&path, &addr, "crop", r#"{"top":50,"bottom":-60}"#),
        Ok(true)
    );
    assert_eq!(
        set(&path, &addr, "crop", r#"{"left":-10,"right":109}"#),
        Ok(true)
    );
    assert_eq!(
        set(&path, &addr, "fill_rect", r#"{"left":-20,"right":119.999}"#),
        Ok(true)
    );
}
