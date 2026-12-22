//! What a plan compiles to, or every fault it is refused with, against the
//! Go program's recorded answers: testdata/compile.txt holds the operations
//! of a plan on one line and the outcome on the next.

/// outcome compiles the operations and words the result as the recording does.
fn outcome(ops: &str) -> String {
    let compiled =
        pptx_ops::parse_plan(format!("{{\"ops\": [{ops}]}}").as_bytes()).and_then(|mut p| {
            let steps = p.compile()?;
            Ok((steps, p.slides()))
        });
    match compiled {
        Ok((steps, slides)) => {
            let names: String = steps.iter().map(|o| format!(" {}", o.name())).collect();
            format!("ok{names} [{}]", slides.join(" "))
        }
        Err(e) => e.to_string().replace('\n', "\\n"),
    }
}

#[test]
fn plans_compile_as_recorded() {
    let lines: Vec<&str> = include_str!("testdata/compile.txt").lines().collect();
    let mut wrong = Vec::new();
    for case in lines.chunks(2) {
        let got = outcome(case[0]);
        if got != case[1] {
            wrong.push(format!("{}\n got: {got}\nwant: {}", case[0], case[1]));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n\n")
    );
}
