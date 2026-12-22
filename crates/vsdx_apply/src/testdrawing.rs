//! The drawings the tests of this crate use, built from the XML under
//! testdata/vsdx, and generated ones for the scaling laws.
use geom::format_num;
use laws::TempDir;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// Drawing is a drawing in a directory of its own, removed with it.
pub(crate) struct Drawing {
    pub dir: TempDir,
    pub path: String,
}

/// Members are a package's zip members by name.
pub(crate) type Members = BTreeMap<String, Vec<u8>>;

/// add_members adds the files under dir to members at their relative
/// paths, those of the common directory where a package holds them.
fn add_members(dir: &Path, at: &str, common: bool, members: &mut Members) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for entry in entries.map(|e| e.unwrap()) {
        let file = entry.file_name().into_string().expect("a UTF-8 name");
        if file == "PROVENANCE.md" || file == "README.md" {
            continue;
        }
        let name = format!("{at}{file}");
        if entry.path().is_dir() {
            add_members(&entry.path(), &format!("{name}/"), common, members);
            continue;
        }
        let name = match name.as_str() {
            "document.xml" if common => "visio/document.xml".into(),
            "app.xml" if common => "docProps/app.xml".into(),
            _ => name,
        };
        members.insert(name, std::fs::read(entry.path()).unwrap());
    }
}

/// members_of returns the zip members of the fixture name.
pub(crate) fn members_of(name: &str) -> Members {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/vsdx");
    let mut members = Members::new();
    add_members(&base.join("common"), "", true, &mut members);
    add_members(&base.join(name), "", false, &mut members);
    members
}

/// write builds members as a package.
pub(crate) fn write(members: &Members) -> Drawing {
    const TYPES: &str = "[Content_Types].xml";
    let (types, rest): (Vec<_>, Vec<_>) = members
        .iter()
        .map(|(n, b)| (&**n, &**b))
        .partition(|(n, _)| *n == TYPES);
    let dir = TempDir::new();
    let path = dir.file("in.vsdx");
    std::fs::write(
        &path,
        opc::build_zip_of(types.into_iter().chain(rest)).unwrap(),
    )
    .unwrap();
    Drawing { dir, path }
}

/// fixture builds the fixture testdata/vsdx/name.
pub(crate) fn fixture(name: &str) -> Drawing {
    write(&members_of(name))
}

/// patched builds the fixture name with, in each member named, the first
/// old text replaced by the new: (member, old, new).
pub(crate) fn patched(name: &str, edits: &[(&str, &str, &str)]) -> Drawing {
    let mut members = members_of(name);
    for (member, old, new) in edits {
        let body = members
            .get_mut(*member)
            .unwrap_or_else(|| panic!("{name} has no {member}"));
        let text = String::from_utf8(std::mem::take(body)).expect("a text member");
        assert!(text.contains(old), "{name}: {member} has no {old:?}");
        *body = text.replacen(old, new, 1).into();
    }
    write(&members)
}

/// blank builds the drawing create writes, without the common members.
pub(crate) fn blank() -> Drawing {
    let mut members = Members::new();
    add_members(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/vsdx/create/blank"),
        "",
        false,
        &mut members,
    );
    write(&members)
}

/// generated_members are the members of a drawing of one page with n
/// rectangles, each an instance of one master with text and a shape data
/// row, every second pair joined by a glued connector.
pub(crate) fn generated_members(n: usize) -> Members {
    let mut members = members_of("v2-master");
    members.insert("visio/pages/page1.xml".into(), generated_page(n).into());
    members
}

/// generated_page is the page of generated_members.
fn generated_page(n: usize) -> String {
    let pin = |i: usize| (1.0 + 1.5 * (i % 50) as f64, 1.0 + (i / 50) as f64);
    let mut b = format!(
        "<?xml version='1.0' encoding='utf-8' ?>\n<PageContents xmlns='{}' xmlns:r='{}' xml:space='preserve'><Shapes>",
        vsdx_vsd::NS_MAIN2012,
        vsdx_vsd::NS_REL
    );
    for i in 0..n {
        let name = if i > 0 {
            format!("Process.{}", i + 1)
        } else {
            "Process".into()
        };
        let (x, y) = pin(i);
        write!(
            b,
            "<Shape ID='{}' NameU='{name}' Name='{name}' Type='Shape' Master='2'><Cell N='PinX' V='{}'/><Cell N='PinY' V='{}'/>\
             <Section N='Property'><Row N='Cost'><Cell N='Value' V='{i}' U='CY'/></Row></Section><Text>Box {i}\n</Text></Shape>",
            i + 1,
            format_num(x),
            format_num(y)
        )
        .unwrap();
    }
    let mut connects = String::new();
    for (k, i) in (0..n.saturating_sub(1)).step_by(2).enumerate() {
        let id = n + k + 1;
        let ((x1, y1), (x2, y2)) = (pin(i), pin(i + 1));
        let width = format_num(x2 - x1);
        write!(
            b,
            "<Shape ID='{id}' NameU='Dynamic connector.{id}' Name='Dynamic connector.{id}' Type='Shape' LineStyle='3' FillStyle='3' TextStyle='3'>\
             <Cell N='PinX' V='{}' F='(BeginX+EndX)/2'/><Cell N='PinY' V='{}' F='(BeginY+EndY)/2'/>\
             <Cell N='Width' V='{width}' F='SQRT((EndX-BeginX)^2+(EndY-BeginY)^2)'/><Cell N='Height' V='0'/>\
             <Cell N='LocPinX' V='{}' F='Width*0.5'/><Cell N='LocPinY' V='0'/>\
             <Cell N='Angle' V='0' F='ATAN2(EndY-BeginY,EndX-BeginX)'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/>\
             <Cell N='BeginX' V='{}'/><Cell N='BeginY' V='{}'/><Cell N='EndX' V='{}'/><Cell N='EndY' V='{}'/><Cell N='ObjType' V='2'/>\
             <Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row>\
             <Row T='LineTo' IX='2'><Cell N='X' V='{width}' F='Width'/><Cell N='Y' V='0'/></Row></Section></Shape>",
            format_num((x1 + x2) / 2.0),
            format_num((y1 + y2) / 2.0),
            format_num((x2 - x1) / 2.0),
            format_num(x1),
            format_num(y1),
            format_num(x2),
            format_num(y2)
        )
        .unwrap();
        write!(
            connects,
            "<Connect FromSheet='{id}' FromCell='BeginX' FromPart='9' ToSheet='{}' ToCell='PinX' ToPart='3'/>\
             <Connect FromSheet='{id}' FromCell='EndX' FromPart='12' ToSheet='{}' ToCell='Connections.X1' ToPart='100'/>",
            i + 1,
            i + 2
        )
        .unwrap();
    }
    b += "</Shapes>";
    if !connects.is_empty() {
        write!(b, "<Connects>{connects}</Connects>").unwrap();
    }
    b + "</PageContents>"
}
