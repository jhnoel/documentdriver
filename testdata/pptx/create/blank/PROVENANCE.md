# create: the template of a new deck (golden)

Written by hand for this repository: the exact members
`pptx_create::template` writes for a 16:9 deck with the default colours and
fonts and the clock 2000-01-01T00:00:00Z. No part was taken from a template
of Microsoft's or of anyone else. `crates/pptx_create` builds them, the
boxes from the slide's width, and `PPTX_CREATE_UPDATE=1 cargo test -p
pptx_create golden` rewrites the files here.

What came from elsewhere, all of it names and numbers PowerPoint looks for:

| What | Source |
|---|---|
| content and relationship types | `crates/ooxml_ctypes` |
| element and attribute names, child order | ECMA-376 Part 1; checked by `tools/conformance` |
| layout names and types (Title Slide `title`, Title and Content `obj`, ...), in this order | the ones PowerPoint's users know |
| ids of masters and layouts from 2147483648 | ECMA-376 Part 1, ST_SlideMasterId and ST_SlideLayoutId |
| the default table style's id in `tableStyles.xml` | the built-in style Medium Style 2 - Accent 1, which PowerPoint knows without a definition |
| PANOSE numbers of Calibri and Arial | the fonts |

Choices:

| Choice | Why |
|---|---|
| no slides, no `p:sldIdLst` | the plan makes exactly the slides it wants |
| Calibri | on every computer with Office; Carlito has its metrics elsewhere |
| accents with a contrast of 4.5 or more against white | text on a filled shape can be white |
| text boxes without insets | text, the bar above the title and shapes at x = 48 line up |
| a notes master with a theme of its own | `slide.set_speaker_notes` needs one |
| no thumbnail, no `docProps/custom.xml`, no printer settings | nothing to say |

PowerPoint has not opened this deck yet: the checks are the Open XML SDK
validator, the schemas and LibreOffice.
