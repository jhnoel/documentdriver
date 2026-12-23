use crate::*;
use gostd::fmt::q;
use gostd::strconv;

/// Kind is the kind of thing an address names.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Kind(pub u8);

/// Address kinds (docs/vsdx-contract-draft.md, section 6).
pub const KIND_PAGE: Kind = Kind(1);

pub const KIND_MASTER: Kind = Kind(2);

pub const KIND_SHAPE: Kind = Kind(3);

pub const KIND_PROP: Kind = Kind(4);

pub const KIND_LAYER: Kind = Kind(5);

pub const KIND_FIELD: Kind = Kind(6);

pub const KIND_ALIAS: Kind = Kind(7);

/// Address is a parsed agent address. Container is the page or master
/// id and PageDup its ~n (1 when absent); Shape the shape id and Dup its
/// ~n (1 when absent); Name the row name of a prop or the layer name; N
/// the 1-based number of a field.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Address {
    pub kind: Kind,
    pub in_master: bool,
    pub container: u32,
    pub page_dup: i64,
    pub shape: u32,
    pub dup: i64,
    pub name: String,
    pub n: i64,
    pub alias: String,
}

/// wantAddress names every form Parse accepts, for an error whose
/// offending part names nothing more specific.
pub(crate) const WANT_ADDRESS: &str = "page<id>, master<id>, page<id>/s<id>, master<id>/s<id>, page<id>/layer:<name>, page<id>/s<id>/prop:<name>, page<id>/s<id>/field:<n> or $alias";

/// badAddress reports that s is not an address where want names the
/// expected form.
pub(crate) fn bad_address(s: &str, want: &str) -> gostd::Error {
    gostd::errorf!("vsdx: bad address {}: want {want}", q(s))
}

/// digitsEnd returns the end of the ASCII digits of s from byte i.
fn digits_end(s: &str, i: usize) -> usize {
    i + s.as_bytes()[i..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .count()
}

/// scanUint32 scans the stored id at s[i:]: one or more ASCII digits in
/// canonical form (no leading zero) that fits a uint32, returning the
/// value and the index past it.
pub(crate) fn scan_uint32(s: &str, i: usize) -> Option<(u32, usize)> {
    let end = digits_end(s, i);
    let digits = &s[i..end];
    if digits.is_empty() || digits.len() > 1 && digits.starts_with('0') {
        return None;
    }
    Some((digits.parse().ok()?, end))
}

/// scanPositiveInt scans a 1-based number at s[i:] in canonical form
/// (no leading zero, so "0" itself is refused), returning the value and
/// the index past it.
pub(crate) fn scan_positive_int(s: &str, i: usize) -> Option<(i64, usize)> {
    let end = digits_end(s, i);
    let digits = &s[i..end];
    if digits.is_empty() || digits.starts_with('0') {
        return None;
    }
    Some((digits.parse().ok()?, end))
}

/// PageID returns the address of a page: "page" and its stored ID
/// ("page0"), and "page0~2" for the second page sharing ID 0 (dup 2;
/// Visio never writes one, but a file may hold one). Chunk V2.
pub fn page_id(id: u32, dup: i64) -> String {
    let mut s = format!("page{id}");
    if dup > 1 {
        s += "~";
        s += &strconv::itoa(dup);
    }
    s
}

/// MasterID returns the address of a master: "master2". Chunk V2.
pub fn master_id(id: u32) -> String {
    format!("master{id}")
}

/// ShapeID returns the address of a shape in a page or master: "page0/s5",
/// and "page0/s5~2" for the second shape sharing id 5 (dup 2). Chunk V2.
pub fn shape_id(container: &str, id: u32, dup: i64) -> String {
    let mut s = format!("{container}/s{id}");
    if dup > 1 {
        s += "~";
        s += &strconv::itoa(dup);
    }
    s
}

/// PropID returns the address of a shape data row: "page0/s5/prop:Cost".
/// Row names are kept as stored; a name holding "/" is written as is and
/// parsed back by taking everything after "prop:". Chunk V2.
pub fn prop_id(shape: &str, row: &str) -> String {
    format!("{shape}/prop:{row}")
}

/// LayerID returns the address of a page layer by its name:
/// "page0/layer:Connector". Chunk V2.
pub fn layer_id(page: &str, name: &str) -> String {
    format!("{page}/layer:{name}")
}

/// FieldID returns the address of the n-th field (1-based, in text
/// order) of a shape's text: "page0/s5/field:1". Chunk V2.
pub fn field_id(shape: &str, n: i64) -> String {
    format!("{shape}/field:{n}")
}

/// Glue returns a connector end's glue as read shows it: "s12" for glue
/// to the whole shape (ToCell PinX), "s12:3" for connection point 3
/// (ToCell Connections.X3), "s12@<ToCell>" for any other ToCell
/// (read-only), "#12..." when id 12 names no shape or several. Chunk V2.
pub fn glue(shape: u32, to_cell: &str, resolved: bool) -> String {
    let base = format!("{}{shape}", if resolved { "s" } else { "#" });
    if to_cell == TO_CELL_PIN {
        return base;
    }
    if let Some(rest) = to_cell.strip_prefix(TO_CELL_CONNECTION_PFX)
        && let Some((n, next)) = scan_positive_int(rest, 0)
        && next == rest.len()
    {
        return format!("{base}:{n}");
    }
    format!("{base}@{to_cell}")
}

/// Parse parses an address an agent typed (page, master, shape, prop,
/// layer or $alias). It fails with an error that names the expected
/// form. Chunk V2.
pub fn parse(s: &str) -> std::result::Result<Address, gostd::Error> {
    if let Some(name) = s.strip_prefix('$') {
        if !cli::valid_alias(name) {
            return Err(bad_address(s, "$alias (ASCII letters, digits, _ and -)"));
        }
        return Ok(Address {
            kind: KIND_ALIAS,
            alias: name.to_string(),
            ..Default::default()
        });
    }

    let mut a = Address {
        page_dup: 1,
        dup: 1,
        ..Default::default()
    };
    let mut i;
    if s.starts_with("page") {
        a.kind = KIND_PAGE;
        i = "page".len();
    } else if s.starts_with("master") {
        a.kind = KIND_MASTER;
        i = "master".len();
    } else {
        return Err(bad_address(s, WANT_ADDRESS));
    }
    let in_master = a.kind == KIND_MASTER;
    // Fails with the form for a master's address, or the one for a page's.
    let bad = |master: &str, page: &str| Err(bad_address(s, if in_master { master } else { page }));
    const MASTER: &str = "master<id> (master2)";
    const PAGE: &str = "page<id> (page0, page5~2)";
    const MASTER_SHAPE: &str = "master<id>/s<id> (master2/s5)";
    const PAGE_SHAPE: &str = "page<id>/s<id> (page0/s5)";
    const PAGE_CHILD: &str =
        "page<id>/s<id> or page<id>/layer:<name> (page0/s5, page0/layer:Connector)";
    const MASTER_ROW: &str = "master<id>/s<id>/prop:<name> or master<id>/s<id>/field:<n> (master2/s5/prop:Cost, master2/s5/field:1)";
    const PAGE_ROW: &str = "page<id>/s<id>/prop:<name> or page<id>/s<id>/field:<n> (page0/s5/prop:Cost, page0/s5/field:1)";

    let Some((id, next)) = scan_uint32(s, i) else {
        return bad(MASTER, PAGE);
    };
    a.container = id;
    i = next;
    if s[i..].starts_with('~') {
        const PAGE_DUP: &str = "page<id> or page<id>~<dup> (dup from 2, page0~2)";
        if in_master {
            return bad(MASTER, PAGE);
        }
        match scan_positive_int(s, i + 1) {
            Some((dup, next)) if dup >= 2 => {
                a.page_dup = dup;
                i = next;
            }
            _ => return Err(bad_address(s, PAGE_DUP)),
        }
    }
    if i == s.len() {
        return Ok(a);
    }
    let Some(rest) = s[i..].strip_prefix('/') else {
        return bad(MASTER, PAGE);
    };
    if !in_master && let Some(name) = rest.strip_prefix("layer:") {
        // An empty name is the address of a layer stored with an empty
        // Name, which read shows as page0/layer: (Visio stores one:
        // dave-howard-vsdx tests/test4_connectors.vsdx).
        a.kind = KIND_LAYER;
        a.name = name.to_string();
        return Ok(a);
    }
    if !rest.starts_with('s') {
        return bad(MASTER_SHAPE, PAGE_CHILD);
    }
    let Some((shape, mut j)) = scan_uint32(rest, 1) else {
        return bad(MASTER_SHAPE, PAGE_SHAPE);
    };
    a.shape = shape;
    if rest[j..].starts_with('~') {
        match scan_positive_int(rest, j + 1) {
            Some((dup, next)) if dup >= 2 => {
                a.dup = dup;
                j = next;
            }
            _ => {
                return bad(
                    "master<id>/s<id> or master<id>/s<id>~<dup> (dup from 2, master2/s5~2)",
                    "page<id>/s<id> or page<id>/s<id>~<dup> (dup from 2, page0/s5~2)",
                );
            }
        }
    }
    a.in_master = in_master;
    if j == rest.len() {
        a.kind = KIND_SHAPE;
        return Ok(a);
    }
    let Some(tail) = rest[j..].strip_prefix('/') else {
        return bad(MASTER_SHAPE, PAGE_SHAPE);
    };
    if let Some(name) = tail.strip_prefix("prop:") {
        if name.is_empty() {
            return bad(
                "master<id>/s<id>/prop:<name> (master2/s5/prop:Cost)",
                "page<id>/s<id>/prop:<name> (page0/s5/prop:Cost)",
            );
        }
        a.kind = KIND_PROP;
        a.name = name.to_string();
        return Ok(a);
    }
    if tail.starts_with("field:") {
        return match scan_positive_int(tail, "field:".len()) {
            Some((n, next)) if next == tail.len() => {
                a.kind = KIND_FIELD;
                a.n = n;
                Ok(a)
            }
            _ => bad(
                "master<id>/s<id>/field:<n> (n from 1, master2/s5/field:1)",
                "page<id>/s<id>/field:<n> (n from 1, page0/s5/field:1)",
            ),
        };
    }
    bad(MASTER_ROW, PAGE_ROW)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The constructors of every kind of address.
    #[test]
    fn builds_addresses() {
        assert_eq!(page_id(0, 1), "page0");
        assert_eq!(page_id(5, 2), "page5~2");
        assert_eq!(master_id(2), "master2");
        assert_eq!(shape_id("page0", 5, 1), "page0/s5");
        assert_eq!(shape_id("page5~2", 5, 2), "page5~2/s5~2");
        assert_eq!(prop_id("page0/s5", "A/B"), "page0/s5/prop:A/B");
        assert_eq!(layer_id("page0", "Connector"), "page0/layer:Connector");
        assert_eq!(field_id("page0/s5", 12), "page0/s5/field:12");
    }

    /// Glue as read shows it.
    #[test]
    fn shows_glue() {
        for (cell, resolved, want) in [
            ("PinX", true, "s12"),
            ("Connections.X3", true, "s12:3"),
            ("Connections.X03", true, "s12@Connections.X03"),
            ("Geometry1.X2", true, "s12@Geometry1.X2"),
            ("PinX", false, "#12"),
            ("Connections.X3", false, "#12:3"),
            ("Geometry1.X2", false, "#12@Geometry1.X2"),
        ] {
            assert_eq!(glue(12, cell, resolved), want);
        }
    }

    /// Every form parse accepts.
    #[test]
    fn parses_addresses() {
        let one = Address {
            page_dup: 1,
            dup: 1,
            ..Default::default()
        };
        let shape = Address {
            kind: KIND_SHAPE,
            shape: 5,
            ..one.clone()
        };
        for (s, want) in [
            (
                "page0",
                Address {
                    kind: KIND_PAGE,
                    ..one.clone()
                },
            ),
            (
                "page5~2",
                Address {
                    kind: KIND_PAGE,
                    container: 5,
                    page_dup: 2,
                    ..one.clone()
                },
            ),
            (
                "master2",
                Address {
                    kind: KIND_MASTER,
                    container: 2,
                    ..one.clone()
                },
            ),
            (
                "page0/s5~2",
                Address {
                    dup: 2,
                    ..shape.clone()
                },
            ),
            ("page0/s5", shape.clone()),
            (
                "master2/s5",
                Address {
                    in_master: true,
                    container: 2,
                    ..shape.clone()
                },
            ),
            (
                "page0/s5/prop:A/B",
                Address {
                    kind: KIND_PROP,
                    name: "A/B".into(),
                    ..shape.clone()
                },
            ),
            (
                "page0/layer:Connector",
                Address {
                    kind: KIND_LAYER,
                    name: "Connector".into(),
                    ..one.clone()
                },
            ),
            (
                "page0/s5/field:2",
                Address {
                    kind: KIND_FIELD,
                    n: 2,
                    ..shape.clone()
                },
            ),
            (
                "$box",
                Address {
                    kind: KIND_ALIAS,
                    alias: "box".into(),
                    ..Default::default()
                },
            ),
            (
                "page5~2/s5",
                Address {
                    container: 5,
                    page_dup: 2,
                    ..shape.clone()
                },
            ),
            (
                "page7/layer:",
                Address {
                    kind: KIND_LAYER,
                    container: 7,
                    ..one.clone()
                },
            ),
            (
                "page0/s5~3/field:4",
                Address {
                    kind: KIND_FIELD,
                    dup: 3,
                    n: 4,
                    ..shape.clone()
                },
            ),
        ] {
            assert_eq!(parse(s).unwrap(), want, "{s}");
        }
    }

    /// Each bad address is refused with an error naming the expected form.
    #[test]
    fn refuses_bad_addresses() {
        for (s, want) in [
            ("slide3", "page<id>"),
            ("page", "page<id> (page0, page5~2)"),
            ("page-1", "page<id> (page0, page5~2)"),
            ("page01", "page<id> (page0, page5~2)"),
            ("page0é", "page<id> (page0, page5~2)"),
            ("page0/", "page<id>/s<id> or page<id>/layer:<name>"),
            ("page0/s", "page<id>/s<id> (page0/s5)"),
            ("page0/s5~1", "~<dup>"),
            ("page0/s5~0", "~<dup>"),
            ("page0/s5~é", "~<dup>"),
            ("page0~1", "~<dup>"),
            ("page0/x5", "/s<id>"),
            ("page0/s5/prop:", "/prop:<name>"),
            ("page0/s5/field:0", "/field:<n>"),
            ("page0/s5/field:01", "/field:<n>"),
            ("page99999999999", "page<id>"),
            ("$", "$alias"),
            ("$1 x", "$alias"),
            ("master2~2", "master<id>"),
            ("", "page<id>"),
            ("master", "master<id>"),
            ("master2/layer:Foo", "master<id>/s<id>"),
            ("page0/s05", "page<id>/s<id>"),
            ("page0/s5/unknown:X", "/prop:<name>"),
        ] {
            let e = parse(s).unwrap_err().to_string();
            assert!(e.contains(want), "{s}: {e}");
        }
    }
}
