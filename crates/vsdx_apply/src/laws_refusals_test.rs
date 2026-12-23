//! Refusals the contract documents: the code, the path, the message, and
//! no output file.
use crate::testdrawing::fixture;
use crate::*;

/// refuses runs plan on the fixture name and checks its refusal.
fn refuses(name: &str, plan: &str, path: &str, message: &str) {
    let (parsed, errs) = vsdx_ops::parse_plan(plan.as_bytes());
    assert!(errs.is_empty(), "{errs:?}");
    let d = fixture(name);
    let out = d.dir.file("out.vsdx");
    let Err(e) = run(
        &d.path,
        parsed.as_ref(),
        &Options {
            out: out.clone(),
            ..Default::default()
        },
    ) else {
        panic!("{plan} applied")
    };
    let e = e
        .with_as::<cli::Error, _>(cli::Error::clone)
        .expect("a contract error");
    assert_eq!(
        (&*e.code, &*e.path),
        (cli::CODE_OPERATION_FAILED, path),
        "{plan}"
    );
    assert!(e.message.contains(message), "{plan}: {}", e.message);
    assert!(
        !std::path::Path::new(&out).exists(),
        "{plan} wrote its output"
    );
}

#[test]
fn refusals() {
    refuses(
        "v1-minimal",
        r#"{"ops":[{"op":"object.add","at":"page0","kind":"connector","from":[10,10],"to":[10,10]}]}"#,
        "ops[0].to",
        "the connector ends coincide",
    );
    refuses(
        "v1-minimal",
        r#"{"ops":[{"op":"object.set","at":"page0/s1","from":[1,2]}]}"#,
        "ops[0].at",
        "page0/s1 is not a 1-D shape",
    );
    refuses(
        "v2-master",
        r#"{"ops":[{"op":"object.delete","at":"page0/s4"}]}"#,
        "ops[0].at",
        "page0/s4 is inherited from master3 (master shape 6)",
    );
}

/// Glue to a cell other than a connection point is refused before the
/// drawing opens.
#[test]
fn glue_to_another_cell() {
    let (_, errs) = vsdx_ops::parse_plan(
        br#"{"ops":[{"op":"object.set","at":"page0/s5","to_glue":"s2@Width"}]}"#,
    );
    let errs: Vec<(String, String)> = errs
        .iter()
        .map(|e| (e.code.clone(), e.path.clone()))
        .collect();
    assert_eq!(
        errs,
        [(
            cli::CODE_INVALID_OPERATION.to_string(),
            "ops[0].to_glue".to_string()
        )]
    );
}
