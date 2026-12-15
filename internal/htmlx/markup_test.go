package htmlx

import (
	"fmt"
	"os"
	"strings"
	"testing"
)

// markupOptions are the options docx parses its html with (strict, aside
// as a block, its empty markers), which read's markup is sent back under.
var markupOptions = Options{Strict: true, Aside: true, SelfClosing: map[string]bool{
	"image": true, "comment-start": true, "comment-end": true, "header": true, "footer": true,
	"section": true, "page-number": true, "page-count": true,
}}

// markup returns markup in the shape docx read writes for a document of
// n paragraphs (modelled on the markup of a 1,700-paragraph corpus
// document): a section with a header and footer, paragraphs carrying an
// id, a style and paragraph CSS, styled spans, bold and italic runs,
// fields, comment markers and links, and a table every 50 paragraphs.
// It is about 230 bytes per paragraph.
func markup(n int) string {
	var b strings.Builder
	b.WriteString("<section data-section=\"1\">\n<header>\n<p id=\"36A81745\" data-style=\"Header\" style=\"text-align:right;\"><opaque data-ref=\"36A81745/opaque:1\" data-kind=\"drawing\"></opaque></p>\n</header>\n")
	b.WriteString("<footer>\n<p id=\"40E3C0A8\" data-style=\"Footer\">Page <span data-field=\"PAGE\" data-ref=\"40E3C0A8/opaque:1\">1</span> of <span data-field=\"NUMPAGES\" data-ref=\"40E3C0A8/opaque:2\">9</span></p>\n</footer>\n")
	for i := 1; i <= n; i++ {
		switch {
		case i%50 == 0:
			fmt.Fprintf(&b, "<table data-table=\"%d\" id=\"table:%d\" style=\"width:100%%;border-top:0.5pt solid currentColor;table-layout:fixed;\"><tbody>\n", i/50, i/50)
			for r := 1; r <= 2; r++ {
				fmt.Fprintf(&b, "<tr id=\"table:%d/row:%d\">\n", i/50, r)
				for c := 1; c <= 2; c++ {
					fmt.Fprintf(&b, "<td id=\"table:%d/row:%d/cell:%d\" style=\"width:50%%;\">\n<p id=\"%08X\" style=\"margin-bottom:2pt;margin-top:2pt;\">Cell text</p>\n</td>\n", i/50, r, c, 0x10000000+i*4+r*2+c)
				}
				b.WriteString("</tr>\n")
			}
			b.WriteString("</tbody></table>\n")
		case i%7 == 0:
			fmt.Fprintf(&b, "<h2 id=\"%08X\">Heading %d</h2>\n", i, i)
		case i%5 == 0:
			fmt.Fprintf(&b, "<p id=\"%08X\" style=\"line-height:2;\"><span data-comment-start=\"%d\" hidden></span><span style=\"font-size:18pt;\"><b>Bold opening<span data-comment-end=\"%d\" hidden></span></b></span> and <a href=\"https://example.com/a?b=1&amp;c=2\">a link</a>.</p>\n", i, i, i)
		default:
			fmt.Fprintf(&b, "<p id=\"%08X\" data-style=\"Body\" style=\"margin-bottom:6pt;text-align:justify;\">Paragraph %d opens <i>with some</i> ordinary text that runs on, &amp; on, <span style=\"color:#FF0000;\">for a while</span>.</p>\n", i, i)
		}
	}
	b.WriteString("</section>\n")
	return b.String()
}

// benchMarkup returns the benchmark's markup: HTMLX_BENCH (a file of
// markup, e.g. a corpus document's read markup) when set, else markup of
// 4,000 paragraphs.
func benchMarkup(b *testing.B) string {
	b.Helper()
	if f := os.Getenv("HTMLX_BENCH"); f != "" {
		data, err := os.ReadFile(f)
		if err != nil {
			b.Fatal(err)
		}
		return string(data)
	}
	return markup(4000)
}

// BenchmarkParseMarkup parses a large document's markup as docx parses
// html (markupOptions): the shape of read's markup sent back.
func BenchmarkParseMarkup(b *testing.B) {
	in := benchMarkup(b)
	if _, err := ParseHTML(in, markupOptions); err != nil {
		b.Fatal(err)
	}
	b.ReportAllocs()
	for b.Loop() {
		if _, err := ParseHTML(in, markupOptions); err != nil {
			b.Fatal(err)
		}
	}
}

// TestParseAllocs guards the parser's allocations: a document's markup
// of 1,000 paragraphs (about 9,000 elements and text nodes) parses in
// at most 2,000 allocations. Before the slabs, the reused buffers and
// the shared names it took about 50,000: one or more per node, name,
// attribute and character reference.
func TestParseAllocs(t *testing.T) {
	in := markup(1000)
	n := testing.AllocsPerRun(5, func() {
		if _, err := ParseHTML(in, markupOptions); err != nil {
			t.Fatal(err)
		}
	})
	if n > 2000 {
		t.Errorf("parse of 1,000 paragraphs made %.0f allocations, want at most 2,000", n)
	}
	t.Logf("%.0f allocations", n)
}
