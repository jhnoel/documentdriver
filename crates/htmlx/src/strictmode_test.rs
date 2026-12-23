use crate::markup_test::self_closing;
use crate::*;

/// Holds the contract's input policy (docs/contract.md,
/// section 7): HTML5 syntax, strict meaning. Strict input parses to the
/// same tree as lenient input wherever it is accepted at all, and refuses
/// what the lenient builder would ignore or invent.
#[test]
fn strict_mode() {
    let lenient = self_closing(&["span", "p"]);
    let strict = Options {
        strict: true,
        ..lenient.clone()
    };
    for input in [
        "<p>a</p><p>b</p>",
        "<p>a<p>b", // optional end tags
        "<ul><li>a<li>b</ul>",
        "<P CLASS=x>a</P>",          // names fold to lower case
        "<p>a<br>b<br/>c</p>",       // void elements, with or without the slash
        "<p>R&D &amp; &nbsp;&#x41;", // references and a bare ampersand
        "<p data-x=1 data-y='2' data-z=\"3\">x</p>",
        "<p><span/>x</p><p/>", // <x/> for the elements read writes empty
        "<p><b><i>x</i></b></p>",
        "<table><tr><td>a<td>b<tr><td>c</table>",
        "text only",
        "",
    ] {
        let got =
            parse_html(input, &strict).unwrap_or_else(|e| panic!("strict refuses {input:?}: {e}"));
        assert_eq!(
            dump(&got),
            dump(&parse_html(input, &lenient).unwrap()),
            "{input:?}"
        );
    }
    for (input, want) in [
        ("<p>a</b>", "</b> has no open <b>"),  // lenient: ignored
        ("a</p>", "</p> has no open <p>"),     // lenient: an empty paragraph
        ("a</br>b", "</br> has no open <br>"), // lenient: a line break
        ("<p>a</p></p>", "</p> has no open <p>"),
        ("</span>", "</span> has no open <span>"),
        ("<b>a", "<b> is not closed"), // lenient: closed at the end
        ("<p><span>a</p>", "<span>"),  // lenient too: an open element across a block end
        ("<ul><li>a</ul></li>", "</li> has no open <li>"),
        ("<!-- note --><p>a</p>", "comment"), // lenient: dropped
        ("<p>a<!--x--></p>", "comment"),
        ("<p><b><i>x</b></i></p>", "</b>"), // misnested
    ] {
        let err = parse_html(input, &strict).unwrap_err();
        let u = err
            .downcast_ref::<UnsupportedError>()
            .unwrap_or_else(|| panic!("{input:?}: {err}"));
        assert!(u.msg.contains(want), "{input:?}: {}, want {want:?}", u.msg);
        assert!(
            u.off > 0 && u.off <= input.len() as i64,
            "{input:?}: offset {}",
            u.off
        );
    }
}

/// A tokenizer parse error refuses the input in
/// both modes, with the WHATWG error name and the place.
#[test]
fn tokenizer_errors_refuse() {
    for (input, code, offset) in [
        ("a < b", "invalid-first-character-of-tag-name", 4),
        ("<p>a</ >", "invalid-first-character-of-tag-name", 7),
        ("<p", "eof-in-tag", 2),
        ("<p title=\"x", "eof-in-tag", 11),
        ("<p>&#1;</p>", "control-character-reference", 7),
        ("<p>&#xD800;</p>", "surrogate-character-reference", 11),
        (
            "<p>&#x110000;</p>",
            "character-reference-outside-unicode-range",
            13,
        ),
        (
            "<p>&#;</p>",
            "absence-of-digits-in-numeric-character-reference",
            5,
        ),
        (
            "<p a=\"1\"b=2>",
            "missing-whitespace-between-attributes",
            -1,
        ),
        ("<p =x>", "unexpected-equals-sign-before-attribute-name", -1),
        ("<p a=>", "missing-attribute-value", -1),
        (
            "<p a=x\"y>",
            "unexpected-character-in-unquoted-attribute-value",
            -1,
        ),
        ("<!x>", "incorrectly-opened-comment", -1),
        (
            "<?xml?>",
            "unexpected-question-mark-instead-of-tag-name",
            -1,
        ),
        ("<p>\0</p>", "unexpected-null-character", -1),
        ("<!--x", "eof-in-comment", -1),
    ] {
        for strict in [false, true] {
            let err = parse_html(
                input,
                &Options {
                    strict,
                    ..Options::default()
                },
            )
            .unwrap_err();
            let se = err
                .downcast_ref::<SyntaxError>()
                .unwrap_or_else(|| panic!("{input:?}: {err}"));
            assert_eq!(se.code, code, "{input:?}");
            assert!(
                offset < 0 || se.offset == offset,
                "{input:?}: offset {}, want {offset}",
                se.offset
            );
            let inside =
                (0..=input.len() as i64).contains(&se.offset) && se.line >= 1 && se.column >= 1;
            assert!(inside, "{input:?}: {se:?}");
        }
    }
}
