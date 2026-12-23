//! Addresses inside a plan (docs/contract.md, Aliases): `$name` and what
//! may follow it, and a table cell where a paragraph is taken.
use crate::laws_test::{read_file, run_text, view_opt, write_docx};
use crate::track_sequence_test::main_xml;
use crate::{ApplyResult, COMMITTED, Options};

/// BODY is a paragraph and a table: one paragraph in cell 1, two in cell 2,
/// a nested table and a paragraph in cell 3.
const BODY: &str = r#"<w:p w14:paraId="0000000A"><w:r><w:t>first</w:t></w:r></w:p><w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/><w:gridCol w:w="100"/><w:gridCol w:w="100"/></w:tblGrid><w:tr><w:tc><w:p w14:paraId="00000011"><w:r><w:t>one</w:t></w:r></w:p></w:tc><w:tc><w:p w14:paraId="00000012"><w:r><w:t>two</w:t></w:r></w:p><w:p w14:paraId="00000013"><w:r><w:t>three</w:t></w:r></w:p></w:tc><w:tc><w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/></w:tblGrid><w:tr><w:tc><w:p w14:paraId="00000014"><w:r><w:t>inner</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p w14:paraId="00000015"/></w:tc></w:tr></w:tbl><w:p w14:paraId="0000000B"><w:r><w:t>last</w:t></w:r></w:p>"#;

/// apply runs ops, a list's items, in direct mode on BODY: the report and
/// the main part afterwards.
fn apply(ops: &str) -> (ApplyResult, String) {
    let (_dir, path) = write_docx(BODY);
    let text = format!(
        r#"{{"base":"{}","author":"Ann","change_mode":"direct","ops":[{ops}]}}"#,
        docx_read::source_hash(&read_file(&path))
    );
    let opt = Options {
        commit: true,
        now: "2026-01-01T00:00:00Z".into(),
        view: view_opt(),
        ..Default::default()
    };
    let r = run_text(&path, &text, opt).unwrap();
    let x = main_xml(&path);
    (r, x)
}

/// write is a text.insert of `new ` before the text at at.
fn write(at: &str) -> String {
    format!(r#"{{"op":"text.insert","at":"{at}","position":"before","with":"new"}}"#)
}

/// A cell that holds one paragraph is that paragraph's address, for a table
/// of the document and for one the plan made, and with a paragraph's own
/// suffix after it.
#[test]
fn a_cell_with_one_paragraph_names_it() {
    let (r, x) = apply(&write("table:1/row:1/cell:1"));
    assert_eq!(r.outcome, COMMITTED, "{:?}", r.diagnostic);
    assert!(
        x.contains("newone") || x.contains("<w:t>new</w:t></w:r><w:r><w:t>one"),
        "{x}"
    );
    assert_eq!(r.changed, ["00000011"]);

    let made = [
        (
            r#"{"op":"table.insert","at":"0000000A","position":"after","rows":2,"columns":2,"as":"t"}"#,
            "$t/row:2/cell:1",
        ),
        (
            r#"{"op":"row.insert","at":"table:2/row:1","position":"after","as":"r-1"}"#,
            "$r-1/row:1/cell:1",
        ),
        (
            r#"{"op":"column.insert","at":"table:2/column:1","position":"after","as":"1c"}"#,
            "$1c/row:1/cell:1",
        ),
        // A new row no `as` names is addressed by its place.
        (
            r#"{"op":"row.insert","at":"table:2/row:1","position":"after"}"#,
            "table:2/row:2/cell:1",
        ),
    ];
    for (op, at) in made {
        let more = format!(
            r#"{op},{},{{"op":"paragraph.format","at":["{at}","0000000B"],"alignment":"center"}},{{"op":"paragraph.insert","at":"{at}","position":"after","html":"below"}}"#,
            write(at)
        );
        let (r, x) = apply(&more);
        assert_eq!(r.outcome, COMMITTED, "{at}: {:?}", r.diagnostic);
        assert_eq!(
            x.matches(r#"<w:jc w:val="center"/>"#).count(),
            3,
            "{at}: {x}"
        );
        let cell = x.split("<w:t>new</w:t>").nth(1).unwrap();
        assert!(
            cell.split("</w:tc>").next().unwrap().contains("below"),
            "{at}: {x}"
        );
    }
}

/// A cell that holds several paragraphs, those of a table in it included,
/// is ambiguous where one is taken; the refusal says how many it holds and
/// names them.
#[test]
fn a_cell_with_several_paragraphs_is_ambiguous() {
    for (at, ids) in [
        ("table:1/row:1/cell:2", ["00000012", "00000013"]),
        ("table:1/row:1/cell:3", ["00000014", "00000015"]),
    ] {
        let (r, x) = apply(&write(at));
        let d = r.diagnostic.unwrap();
        assert_eq!(
            (d.code.as_str(), d.path.as_str(), d.matches),
            ("ambiguous", "ops[0].at", 2),
            "{}",
            d.message
        );
        assert!(ids.iter().all(|id| d.message.contains(id)), "{}", d.message);
        assert!(!x.contains("new"));
    }
    let list = r#"{"op":"paragraph.format","at":["0000000A","table:1/row:1/cell:2"],"alignment":"center"}"#;
    let d = apply(list).0.diagnostic.unwrap();
    assert_eq!(
        (d.code.as_str(), d.path.as_str()),
        ("ambiguous", "ops[0].at[1]")
    );
}

/// The members of a list paragraph.insert makes are $p/paragraph:N, in an
/// operation and in the result's aliases; $p names them all.
#[test]
fn members_of_a_list() {
    let insert = r#"{"op":"paragraph.insert","at":"0000000A","position":"after","html":["a","b <equation display=\"inline\">x</equation>"],"as":"p"}"#;
    let (r, x) = apply(&format!("{insert},{}", write("$p/paragraph:2")));
    assert_eq!(r.outcome, COMMITTED, "{:?}", r.diagnostic);
    assert_eq!(
        r.aliases.keys().collect::<Vec<_>>(),
        ["p/paragraph:1", "p/paragraph:2"]
    );
    assert!(x.find("<w:t>a</w:t>") < x.find("<w:t>new</w:t>"), "{x}");
    let (r, x) = apply(&format!(
        r#"{insert},{{"op":"equation.delete","at":"$p/paragraph:2/equation:1"}}"#
    ));
    assert_eq!(r.outcome, COMMITTED, "{:?}", r.diagnostic);
    assert!(!x.contains("oMath>"), "{x}");
    let (r, _) = apply(&format!(
        r#"{insert},{{"op":"paragraph.delete","at":["$p"]}}"#
    ));
    assert_eq!(
        (r.outcome, r.aliases.len()),
        (COMMITTED, 0),
        "{:?}",
        r.diagnostic
    );

    for (at, want) in [
        ("$p", ("ambiguous", 2)),
        ("$p/paragraph:3", ("not_found", 0)),
        ("$p_2", ("not_found", 0)),
        ("$q", ("not_found", 0)),
        ("$p/row:1/cell:1", ("not_found", 0)),
    ] {
        let d = apply(&format!("{insert},{}", write(at)))
            .0
            .diagnostic
            .unwrap();
        assert_eq!(
            (d.code.as_str(), d.matches, d.path.as_str()),
            (want.0, want.1, "ops[1].at"),
            "{at}: {}",
            d.message
        );
    }
}

/// $name of a table is the table where one is taken, also beside it, and is
/// no paragraph; the old cell names are gone.
#[test]
fn a_table_alias() {
    let t =
        r#"{"op":"table.insert","at":"0000000A","position":"after","rows":1,"columns":1,"as":"t"}"#;
    let (r, x) = apply(&format!(
        r#"{t},{{"op":"paragraph.insert","at":"$t","position":"after","html":"under"}}"#
    ));
    assert_eq!(r.outcome, COMMITTED, "{:?}", r.diagnostic);
    assert_eq!(r.aliases, [("t".to_string(), "table:1".to_string())].into());
    let under = x.find("<w:t>under</w:t>").unwrap();
    assert!(
        x.find("</w:tbl>").unwrap() < under && under < x.find("<w:t>one</w:t>").unwrap(),
        "{x}"
    );
    for at in ["$t", "$t_r1c1"] {
        let d = apply(&format!("{t},{}", write(at))).0.diagnostic.unwrap();
        assert_eq!(
            (d.code.as_str(), d.path.as_str()),
            ("not_found", "ops[1].at"),
            "{at}"
        );
    }
}

/// The table paragraph.insert goes beside is the one read shows under the
/// address, nested tables counted; one inside another takes none.
#[test]
fn beside_a_table_as_read_counts_it() {
    let second = r#"{"op":"table.insert","at":"0000000B","position":"after","rows":1,"columns":1}"#;
    let (r, x) = apply(&format!(
        r#"{second},{{"op":"paragraph.insert","at":"table:3","position":"before","html":"over"}}"#
    ));
    assert_eq!(r.outcome, COMMITTED, "{:?}", r.diagnostic);
    assert!(x.find("<w:t>last</w:t>") < x.find("<w:t>over</w:t>"), "{x}");
}

/// A name an earlier operation gave is refused.
#[test]
fn a_name_given_twice() {
    let op = r#"{"op":"paragraph.insert","at":"0000000A","position":"after","html":"a","as":"n"}"#;
    let d = apply(&format!("{op},{op}")).0.diagnostic.unwrap();
    assert_eq!(
        (d.code.as_str(), d.path.as_str()),
        ("invalid_operation", "ops[1].as")
    );
}
