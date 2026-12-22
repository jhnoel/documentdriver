//! The scaling gate of create: a plan of four times the slides costs at
//! most linearly more.
use crate::*;

/// plan returns the text of a plan that makes n slides with a title,
/// bullets, a shape and notes.
fn plan(n: usize) -> String {
    let slides: Vec<String> = (0..n)
        .map(|i| {
            format!(
                r#"{{"op":"slide.add","layout":"slideLayout2","as":"s{i}"}},
{{"op":"text.set","at":"$s{i}/s2","html":"Slide {i}"}},
{{"op":"text.set","at":"$s{i}/s3","html":"<p>One</p><p data-level=\"2\">Two</p>"}},
{{"op":"object.add","at":"$s{i}","kind":"shape","name":"Box","geom":"rect","box":[48,300,200,60],"fill":{{"scheme":"accent1"}}}},
{{"op":"slide.set_speaker_notes","at":"$s{i}","html":"Note"}}"#
            )
        })
        .collect();
    format!(r#"{{"ops":[{}]}}"#, slides.join(","))
}

#[test]
fn slides() {
    let setup = |n: usize| -> gostd::Result<Box<dyn Fn() -> gostd::Result<()>>> {
        let text = plan(n / 8);
        let opt = Options {
            out: "never-written.pptx".into(),
            dry_run: true,
            ..Options::default()
        };
        Ok(Box::new(move || run(Some(text.as_bytes()), &opt).map(drop)))
    };
    laws::scales("scaling_test::slides", "pptx create slides", &setup);
    laws::time_scales("scaling_test::slides", "pptx create slides", &setup);
}
