//! The peak memory of a plan does not grow with its operations. The one test
//! here has a process of its own, whose peak is the plans' alone.
#![forbid(unsafe_code)]
#![cfg(target_os = "linux")]

use ooxml_ctypes as ct;
use std::fmt::Write;
use std::path::Path;

/// peak returns the process's peak resident memory so far, in KiB.
fn peak() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find_map(|l| l.strip_prefix("VmHWM:")).unwrap();
    line.trim().trim_end_matches(" kB").parse().unwrap()
}

/// workbook returns a workbook of one sheet, Data, of rows rows, and the size
/// of the sheet's text.
fn workbook(rows: usize) -> (Vec<u8>, usize) {
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const PKG: &str = "http://schemas.openxmlformats.org/package/2006";
    let ns = xlsx_sml::NS_MAIN;
    let mut sheet = format!(r#"<worksheet xmlns="{ns}"><sheetData>"#);
    for r in 1..=rows {
        write!(sheet, r#"<row r="{r}">"#).unwrap();
        for c in ["A", "B", "C", "D", "E"] {
            write!(sheet, r#"<c r="{c}{r}"><v>{r}</v></c>"#).unwrap();
        }
        sheet += "</row>";
    }
    sheet += "</sheetData></worksheet>";
    let size = sheet.len();
    let rel = |typ: &str, target: &str| {
        format!(r#"<Relationships xmlns="{PKG}/relationships"><Relationship Id="rId1" Type="{typ}" Target="{target}"/></Relationships>"#)
    };
    let types = format!(
        r#"<Types xmlns="{PKG}/content-types"><Default Extension="rels" ContentType="{}"/><Override PartName="/xl/workbook.xml" ContentType="{}"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="{}"/></Types>"#,
        ct::CT_PACKAGE_RELATIONSHIPS,
        ct::CT_SPREADSHEETML_SHEET_MAIN,
        ct::CT_SPREADSHEETML_WORKSHEET
    );
    let book = format!(r#"<workbook xmlns="{ns}" xmlns:r="{REL}"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>"#);
    let members = [
        ("[Content_Types].xml", types),
        ("_rels/.rels", rel(ct::REL_OFFICE_DOCUMENT, "xl/workbook.xml")),
        ("xl/workbook.xml", book),
        ("xl/_rels/workbook.xml.rels", rel(ct::REL_WORKSHEET, "worksheets/sheet1.xml")),
        ("xl/worksheets/sheet1.xml", sheet),
    ];
    (opc::build_zip(&members.map(|(name, body)| opc::ZipMember { name: name.into(), body })).unwrap(), size)
}

/// apply runs a plan of n operations, the i-th op(i), on the workbook at path.
fn apply(path: &Path, n: usize, op: &dyn Fn(usize) -> String) {
    let ops: Vec<String> = (1..=n).map(op).collect();
    let (plan, errs) = xlsx_ops::parse_plan(format!(r#"{{"ops":[{}]}}"#, ops.join(",")).as_bytes());
    let mut plan = plan.unwrap_or_else(|| panic!("{errs:?}"));
    let mut opt = xlsx_apply::Options::default();
    opt.dry_run = true;
    xlsx_apply::run(path.to_str().unwrap(), &mut plan, &opt).unwrap();
}

#[test]
fn peak_does_not_grow_with_operations() {
    let path = std::env::temp_dir().join(format!("documentdriver-memory-{}.xlsx", std::process::id()));
    let (data, size) = workbook(4000);
    std::fs::write(&path, data).unwrap();
    let ops: [(&str, &dyn Fn(usize) -> String); 3] = [
        ("cell.set", &|i| format!(r#"{{"op":"cell.set","at":"Data!A{}","value":{i}}}"#, i * 9)),
        ("row.insert", &|i| format!(r#"{{"op":"row.insert","at":"Data!{i}:{i}","position":"before"}}"#)),
        // An edit in place before each rewrite, so that the overlay is flushed.
        ("both", &|i| match i % 2 {
            0 => format!(r#"{{"op":"row.insert","at":"Data!{i}:{i}","position":"before"}}"#),
            _ => format!(r#"{{"op":"cell.set","at":"Data!B{}","value":{i}}}"#, i * 9),
        }),
    ];
    let grown = ops.map(|(name, op)| {
        let peak_after = |n| {
            apply(&path, n, op);
            peak()
        };
        // A run keeps some memory whatever its length (the text of a part a
        // patch is over): what a second short run adds is that.
        let (one, two, long) = (peak_after(2), peak_after(2), peak_after(14));
        (name, ((long - two).saturating_sub(two - one)) * 1024)
    });
    std::fs::remove_file(&path).unwrap();
    // Keeping one text an operation would add 12 of them (6 for "both").
    for (name, grown) in grown {
        assert!(grown < 3 * size, "14 {name} peak {grown} bytes above 2, on a sheet of {size}");
    }
}
