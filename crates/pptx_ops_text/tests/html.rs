//! What the text grammar reads, renders back and refuses.

use pptx_ops_text::{err_grammar, normalise, parse, parse_edit, render};

fn check_normalise(cases: &[(&str, &str)]) {
    for (input, want) in cases {
        let got = normalise(input).unwrap_or_else(|e| panic!("normalise({input:?}): {e}"));
        assert_eq!(&got, want, "normalise({input:?})");
        assert_eq!(normalise(&got).unwrap(), got, "not idempotent on {got:?}");
    }
}

fn check_errors(cases: &[(&str, &str)]) {
    for (input, want) in cases {
        let err = parse(input).expect_err(input);
        assert!(
            err.is(&err_grammar()),
            "parse({input:?}): {err} does not wrap err_grammar"
        );
        assert!(
            err.to_string().contains(want),
            "parse({input:?}): {err}, want it to mention {want:?}"
        );
    }
}

#[test]
fn normalises() {
    check_normalise(&[
        ("", "<p></p>"),
        ("Cache", "<p>Cache</p>"),
        ("<b>API</b> Gateway", "<p><b>API</b> Gateway</p>"),
        ("<p>a</p>\n  <p>b</p>", "<p>a</p><p>b</p>"),
        (
            r##"<span style="font-size:18pt"><b>X</b> Y</span>"##,
            r##"<p><b><span style="font-size:18pt">X</span></b><span style="font-size:18pt"> Y</span></p>"##,
        ),
        ("<i><b>x</b></i>", "<p><b><i>x</i></b></p>"),
        (r##"<u data-u="sng">x</u>"##, "<p><u>x</u></p>"),
        (
            r##"<u data-u="dbl">x</u>"##,
            r##"<p><u data-u="dbl">x</u></p>"##,
        ),
        ("a<br>b<br/>c", "<p>a<br/>b<br/>c</p>"),
        ("a<span></span>b", "<p>ab</p>"),
        ("<b></b>", "<p><b></b></p>"),
        (
            r##"<span style="color:#ff0000">r</span>"##,
            r##"<p><span style="color:#FF0000" data-color="#FF0000">r</span></p>"##,
        ),
        (
            r##"<span style="color:var(--accent1)">r</span>"##,
            r##"<p><span style="color:var(--accent1)">r</span></p>"##,
        ),
        (
            r##"<span data-color="accent1 #4472C4">r</span>"##,
            r##"<p><span style="color:var(--accent1)">r</span></p>"##,
        ),
        (
            r##"<span style="color:#7F7F7F" data-color="accent2 lumMod=75000 #7f7f7f">r</span>"##,
            r##"<p><span style="color:#7F7F7F" data-color="accent2 lumMod=75000 #7F7F7F">r</span></p>"##,
        ),
        (
            r##"<span data-color="tx1 lumMod=50000 #?">r</span>"##,
            r##"<p><span data-color="tx1 lumMod=50000 #?">r</span></p>"##,
        ),
        (
            r##"<span style="color:ff0000">r</span><span style="color:#0a8">s</span>"##,
            r##"<p><span style="color:#FF0000" data-color="#FF0000">r</span><span style="color:#00AA88" data-color="#00AA88">s</span></p>"##,
        ),
        (
            r##"<span style="color:transparent">r</span>"##,
            r##"<p><span style="color:transparent">r</span></p>"##,
        ),
        (
            r##"<span data-fill="gradFill">r</span>"##,
            r##"<p><span data-fill="gradFill">r</span></p>"##,
        ),
        (
            r##"<span style="font-family:var(--mj-lt); font-size: 10.555pt;">r</span>"##,
            r##"<p><span style="font-size:10.56pt;font-family:var(--mj-lt)">r</span></p>"##,
        ),
        (
            r##"<span style="font-family:&quot;Bob's; Font&quot;">r</span>"##,
            r##"<p><span style="font-family:'Bob\'s; Font'">r</span></p>"##,
        ),
        (
            r##"<span style="font-weight:bold;font-style:italic;text-decoration:underline line-through">r</span>"##,
            r##"<p><b><i><u><s>r</s></u></i></b></p>"##,
        ),
        (
            r##"<span style="font-weight:normal;font-style:normal;text-decoration:none">r</span>"##,
            r##"<p><span style="font-weight:normal;font-style:normal;text-decoration:none">r</span></p>"##,
        ),
        (
            r##"<p style="text-align:center" data-level="2">x</p>"##,
            r##"<p style="text-align:center" data-level="2">x</p>"##,
        ),
        (
            r##"<p data-level="1" data-algn="ctr">x</p>"##,
            r##"<p style="text-align:center">x</p>"##,
        ),
        (
            r##"<p data-algn="dist">x</p>"##,
            r##"<p data-algn="dist">x</p>"##,
        ),
        (
            r##"<p data-bullet="none">x</p>"##,
            r##"<p data-bullet="none">x</p>"##,
        ),
        (
            r##"<ul><li data-char="•">a</li></ul><ul><li data-char="-" data-level="2">b</li></ul><ol><li data-type="arabicPeriod">c</li></ol>"##,
            r##"<ul><li data-char="•">a</li><li data-level="2" data-char="-">b</li></ul><ol><li data-type="arabicPeriod">c</li></ol>"##,
        ),
        (
            "<p>R&amp;D &lt;x&gt; &#8226; &#x41; &apos;q&apos; a>b</p>",
            "<p>R&amp;D &lt;x&gt; • A 'q' a&gt;b</p>",
        ),
    ]);
}

/// The paragraph and run formatting beyond alignment, level, bullet choice,
/// bold, italic, underline, size, colour and font.
#[test]
fn normalises_formatting() {
    check_normalise(&[
        (
            r##"<p style="line-height:150%;margin-top:6pt;margin-bottom:12.5pt">x</p>"##,
            r##"<p style="line-height:150%;margin-top:6pt;margin-bottom:12.5pt">x</p>"##,
        ),
        (
            r##"<p style="text-indent:-18pt;margin-left:18.0pt;tab-size:36pt;margin-right:1pt">x</p>"##,
            r##"<p style="margin-left:18pt;margin-right:1pt;text-indent:-18pt;tab-size:36pt">x</p>"##,
        ),
        (
            r##"<p style="line-height:090.50%">x</p>"##,
            r##"<p style="line-height:90.5%">x</p>"##,
        ),
        (
            r##"<p data-tabs="36pt 72pt:ctr" dir="rtl">x</p>"##,
            r##"<p data-tabs="36pt 72pt:ctr" dir="rtl">x</p>"##,
        ),
        (
            r##"<ol><li data-type="arabicPeriod" data-start="3">a</li></ol>"##,
            r##"<ol><li data-type="arabicPeriod" data-start="3">a</li></ol>"##,
        ),
        (
            r##"<ul><li data-char="•" data-bu-font="'Wingdings'" data-bu-size="75%" data-bu-color="accent2 #ED7D31">a</li></ul>"##,
            r##"<ul><li data-char="•" data-bu-font="'Wingdings'" data-bu-size="75%" data-bu-color="accent2 #ED7D31">a</li></ul>"##,
        ),
        (
            r##"<p data-bu-font="var(--mn-lt)" data-bu-size="text" data-bu-color="text">a</p>"##,
            r##"<p data-bu-font="var(--mn-lt)" data-bu-size="text" data-bu-color="text">a</p>"##,
        ),
        (
            r##"<p data-bu-size="12pt" data-bu-color="#FF0000">a</p>"##,
            r##"<p data-bu-size="12pt" data-bu-color="#FF0000">a</p>"##,
        ),
        (
            r##"<s>x</s><s data-strike="dblStrike">y</s><span data-strike="noStrike">z</span>"##,
            r##"<p><s>x</s><s data-strike="dblStrike">y</s><span data-strike="noStrike">z</span></p>"##,
        ),
        (
            r##"H<span style="vertical-align:-25%">2</span>O"##,
            r##"<p>H<span style="vertical-align:-25%">2</span>O</p>"##,
        ),
        (
            r##"<span style="text-transform:uppercase">a</span><span style="font-variant:small-caps">b</span><span style="text-transform:none">c</span>"##,
            r##"<p><span style="text-transform:uppercase">a</span><span style="font-variant:small-caps">b</span><span style="text-transform:none">c</span></p>"##,
        ),
        (
            r##"<span style="letter-spacing:-0.5pt">x</span>"##,
            r##"<p><span style="letter-spacing:-0.5pt">x</span></p>"##,
        ),
        (
            r##"<span style="background-color:#ffff00">x</span>"##,
            r##"<p><span style="background-color:#FFFF00" data-highlight="#FFFF00">x</span></p>"##,
        ),
        (
            r##"<span style="background-color:var(--accent1)">x</span>"##,
            r##"<p><span style="background-color:var(--accent1)">x</span></p>"##,
        ),
        (
            r##"<span data-highlight="prst:yellow #FFFF00">x</span>"##,
            r##"<p><span style="background-color:#FFFF00" data-highlight="prst:yellow #FFFF00">x</span></p>"##,
        ),
        (
            r##"<p lang="en-US">a<b>b</b></p>"##,
            r##"<p lang="en-US">a<b>b</b></p>"##,
        ),
        (
            r##"<span lang="en-US">a</span><span lang="en-US">b</span>"##,
            r##"<p lang="en-US">ab</p>"##,
        ),
        (
            r##"<p lang="en-US">a<span lang="de-DE">b</span></p>"##,
            r##"<p><span lang="en-US">a</span><span lang="de-DE">b</span></p>"##,
        ),
        (
            r##"<p lang="en-US">a<span lang="">b</span></p>"##,
            r##"<p><span lang="en-US">a</span>b</p>"##,
        ),
        (
            r##"<p lang="en-US">a<br/>b</p>"##,
            r##"<p lang="en-US">a<br/>b</p>"##,
        ),
        (
            r##"<b><a href="https://x.test/a?b=1&amp;c=2">x</a></b>"##,
            r##"<p><a href="https://x.test/a?b=1&amp;c=2"><b>x</b></a></p>"##,
        ),
        (
            r##"<a href="mailto:a@b.test" title="Mail">x</a>"##,
            r##"<p><a href="mailto:a@b.test" title="Mail">x</a></p>"##,
        ),
        (
            r##"<a href="#" data-href="ppaction://hlinkshowjump?jump=nextslide">x</a>"##,
            r##"<p><a href="#" data-href="ppaction://hlinkshowjump?jump=nextslide">x</a></p>"##,
        ),
    ]);
}

/// The input is HTML5, so what HTML lets an author write differently means
/// the same as the form read shows: upper-case names, end tags HTML makes
/// optional, <br> without a slash, unquoted attribute values, named
/// character references and a bare ampersand.
#[test]
fn reads_html5_syntax() {
    let cases = [
        ("<P>x</P>", "<p>x</p>"),
        ("<p>x", "<p>x</p>"),
        ("<p>a<p>b", "<p>a</p><p>b</p>"),
        ("<p>a<br>b</p>", "<p>a<br/>b</p>"),
        ("<p data-level=2>x</p>", r##"<p data-level="2">x</p>"##),
        ("<p>R&D</p>", "<p>R&amp;D</p>"),
        ("<p>a&nbsp;b &mdash; c</p>", "<p>a\u{00a0}b \u{2014} c</p>"),
        (
            r##"<ul><li data-char="-">a<li data-char="-">b</ul>"##,
            r##"<ul><li data-char="-">a</li><li data-char="-">b</li></ul>"##,
        ),
        ("<p><B>x</B></p>", "<p><b>x</b></p>"),
    ];
    for (input, same) in cases {
        assert_eq!(
            normalise(input).unwrap(),
            normalise(same).unwrap(),
            "{input:?}"
        );
    }
}

#[test]
fn refuses() {
    check_errors(&[
        ("<div>x</div>", "<div>"),
        ("<p class=\"x\">x</p>", "attribute class"),
        ("<p><b>x</p>", "<b>"),
        ("<b>x", "<b> is not closed"),
        ("<p>x</b>", "</b> has no open <b>"),
        ("a < b", "invalid-first-character-of-tag-name"),
        ("<!-- c -->x", "comment"),
        ("x<p>y</p>", "beside block"),
        ("<p>y</p><b>x</b>", "inline <b> beside block"),
        ("<li>x</li>", "<li> outside"),
        ("<ul><li>x</li></ul>", "needs data-char"),
        ("<ol><li data-char=\"•\">x</li></ol>", "attribute data-char"),
        (
            "<ol><li data-type=\"bogus\">x</li></ol>",
            "want one of alphaLcParenBoth",
        ),
        (r##"<p data-algn="middle">x</p>"##, "want one of l, ctr"),
        (r##"<u data-u="squiggle">x</u>"##, "want one of none"),
        (
            r##"<span data-color="sys:notAColour">x</span>"##,
            "want one of scrollBar",
        ),
        (
            r##"<span data-color="prst:reddish">x</span>"##,
            "want one of aliceBlue",
        ),
        (
            r##"<span data-color="hsl:21600000,0,0">x</span>"##,
            "want an integer from 0",
        ),
        (
            r##"<span data-color="accent1 alpha=100001">x</span>"##,
            "want an integer from 0 to 100000",
        ),
        (
            r##"<span data-color="accent1 inv=1">x</span>"##,
            "takes no value",
        ),
        ("<ul><ul><li data-char=\"•\">x</li></ul></ul>", "only <li>"),
        ("<ul></ul>", "empty <ul>"),
        ("<p><p>x</p></p>", "</p> has no open <p>"),
        (r##"<p style="color:red">x</p>"##, "text-align"),
        (
            r##"<p style="text-align:middle">x</p>"##,
            "text-align:middle",
        ),
        (r##"<p data-level="10">x</p>"##, "data-level"),
        (r##"<p data-bullet="char">x</p>"##, "data-bullet"),
        (
            r##"<span style="font-weight:normal"><span style="font-weight:bold">x</span></span>"##,
            "font-weight:bold inside a span that sets it normal",
        ),
        (
            r##"<span style="font-weight:900">x</span>"##,
            "want bold or normal",
        ),
        (
            r##"<span style="text-decoration:overline">x</span>"##,
            "want underline, line-through or none",
        ),
        (
            r##"<b><span style="font-weight:normal">x</span></b>"##,
            "font-weight:normal inside <b>",
        ),
        (
            r##"<span style="font-size:12px">x</span>"##,
            "font-size:12px",
        ),
        (
            r##"<span style="font-size:0.5pt">x</span>"##,
            "out of range",
        ),
        (r##"<span style="color:red">x</span>"##, "color:red"),
        (
            r##"<span style="color:var(--accent9)">x</span>"##,
            "want one of bg1",
        ),
        (
            r##"<span style="color:#FF0000" data-color="accent1 lumMod=50000 #00FF00">x</span>"##,
            "disagree",
        ),
        (
            r##"<span style="color:#FF0000" data-color="#00FF00">x</span>"##,
            "disagree",
        ),
        (
            r##"<span style="color:var(--accent1)" data-color="accent1 lumMod=1 #?">x</span>"##,
            "data-color goes with",
        ),
        (
            r##"<span data-color="accent1 frob=1">x</span>"##,
            "not a colour modifier",
        ),
        (
            r##"<span data-color="accent1 lumMod">x</span>"##,
            "needs a value",
        ),
        (
            r##"<span data-color="accent1" data-fill="gradFill">x</span>"##,
            "both",
        ),
        (r##"<span data-fill="radial">x</span>"##, "data-fill"),
        (
            r##"<span style="font-family:Arial">x</span>"##,
            "font-family",
        ),
        (
            r##"<span style="font-size:12pt"><span style="font-size:14pt">x</span></span>"##,
            "contradicts",
        ),
        (r##"<u data-u="dbl"><u>x</u></u>"##, "contradicts"),
        (r##"<u data-u="none">x</u>"##, "text-decoration:none"),
        (
            r##"<span style="x:1;x:1">x</span>"##,
            "not in the text grammar",
        ),
        (
            "<aside><p>x</p></aside>",
            "unsupported HTML element <aside>",
        ),
        (r##"<br data-x="1"/>"##, "takes no attributes"),
        ("</br>", "</br>"),
        ("&#1;", "control-character-reference"),
        ("a\x01b", "XML"),
        ("<span title=a>x</span>", "attribute title"),
        (r##"<b b="1">x</b>"##, "attribute b"),
        (
            r##"<p style="text-align:left" style="x">x</p>"##,
            "duplicate HTML attribute style",
        ),
    ]);
}

#[test]
fn refuses_formatting() {
    check_errors(&[
        (r##"<p style="line-height:1.5">x</p>"##, "line-height"),
        (
            r##"<p style="line-height:150.0001%">x</p>"##,
            "three decimals",
        ),
        (
            r##"<p style="margin-top:20000pt">x</p>"##,
            "want 0pt to 1584pt",
        ),
        (r##"<p style="margin-left:-1pt">x</p>"##, "margin-left"),
        (
            r##"<p style="text-indent:5000pt">x</p>"##,
            "want -4032pt to 4032pt",
        ),
        (r##"<p style="color:red">x</p>"##, "paragraphs take"),
        (r##"<p data-start="2">x</p>"##, "data-start"),
        (
            r##"<ol><li data-type="arabicPeriod" data-start="0">x</li></ol>"##,
            "want an integer from 1 to 32767",
        ),
        (r##"<p data-bu-size="10%">x</p>"##, "25%"),
        (r##"<p data-bu-size="75.0005%">x</p>"##, "25%"),
        (r##"<p data-bu-font="Arial">x</p>"##, "data-bu-font"),
        (r##"<p data-bu-color="accent9">x</p>"##, "want one of bg1"),
        (r##"<p data-tabs="36pt:left">x</p>"##, "want one of l, ctr"),
        (r##"<p data-tabs="">x</p>"##, "empty data-tabs"),
        (r##"<p dir="auto">x</p>"##, "dir"),
        (r##"<s data-strike="noStrike">x</s>"##, "span data-strike"),
        (
            r##"<s data-strike="tripleStrike">x</s>"##,
            "want one of noStrike",
        ),
        (
            r##"<s><s data-strike="dblStrike">x</s></s>"##,
            "contradicts",
        ),
        (
            r##"<span data-strike="sngStrike">x</span>"##,
            "only noStrike",
        ),
        (
            r##"<span style="vertical-align:super">x</span>"##,
            "vertical-align",
        ),
        (
            r##"<span style="text-transform:lowercase">x</span>"##,
            "text-transform",
        ),
        (
            r##"<span style="font-variant:small-caps;text-transform:uppercase">x</span>"##,
            "contradict",
        ),
        (
            r##"<span style="letter-spacing:5000pt">x</span>"##,
            "letter-spacing",
        ),
        (
            r##"<span style="background-color:transparent">x</span>"##,
            "background-color",
        ),
        (r##"<span lang="en US">x</span>"##, "no spaces"),
        ("<a>x</a>", "needs href"),
        (r##"<a href="">x</a>"##, "empty href"),
        (r##"<a data-href="file:///x">x</a>"##, "needs href"),
        (r##"<a href="#" data-link="x">x</a>"##, "data-link"),
        (
            r##"<a href="https://a.test"><a href="https://b.test">x</a></a>"##,
            "<a> inside an open <a>",
        ),
        (
            r##"<a href="https://a.test" target="_blank">x</a>"##,
            "attribute target",
        ),
    ]);
}

/// A value in the grammar's form that its schema range or values do not
/// allow (a defect read shows as the file stores it) is a grammar error for
/// parse and read by parse_edit, which renders it back unchanged, so read's
/// html for it is a fixed point.
#[test]
fn parse_edit_reads_out_of_range() {
    for h in [
        r##"<p data-bu-size="10%">x</p>"##,
        r##"<p data-bu-size="0.5pt">x</p>"##,
        r##"<p style="line-height:99000%">x</p>"##,
        r##"<p style="margin-top:-0.05pt">x</p>"##,
        r##"<p style="margin-left:-1pt">x</p>"##,
        r##"<p style="text-indent:-7874pt">x</p>"##,
        r##"<ol><li data-type="arabicPeriod" data-start="0">x</li></ol>"##,
        r##"<p><span style="font-size:0.5pt">x</span></p>"##,
        r##"<p><span style="letter-spacing:-5000pt">x</span></p>"##,
        r##"<ol><li data-type="arabicPeriod" data-start="x">a</li></ol>"##,
        r##"<ol><li data-type="romanFoo">x</li></ol>"##,
        r##"<ul><li data-char="">x</li></ul>"##,
        r##"<p data-algn="middle" data-level="12" data-tabs="-1pt 2pt:mid">x</p>"##,
        r##"<p data-bu-color="accent9 #?" lang="en US">x</p>"##,
        r##"<p><u data-u="wavyTriple"><s data-strike="triple"><span style="font-size:-1pt;color:var(--phClr)" data-highlight="#F00">x</span></s></u></p>"##,
    ] {
        assert!(parse(h).expect_err(h).is(&err_grammar()), "{h}");
        let b = parse_edit(h).unwrap_or_else(|e| panic!("parse_edit({h}): {e}"));
        assert_eq!(render(&b), h);
    }
    // Anything else parse refuses, parse_edit refuses too.
    for h in [
        r##"<p data-bu-size="75.0005%">x</p>"##,
        r##"<p style="line-height:1.5">x</p>"##,
        r##"<p data-level="0">x</p>"##,
        r##"<p data-tabs="1pt:a:b">x</p>"##,
        r##"<p><span data-color="hsl:1,2">x</span></p>"##,
    ] {
        assert!(parse_edit(h).expect_err(h).is(&err_grammar()), "{h}");
    }
}
