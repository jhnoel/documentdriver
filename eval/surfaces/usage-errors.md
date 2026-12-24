# What agents typed that the surfaces refused

From the calls of 496 trials: the pilot (210, Sonnet and Haiku), its second
command line arm (70) and the 216 with Opus. A number is trials in which the
form was refused at least once. In the CLI column the first pair is the pilot,
before → after positional addresses (70 trials each), and the second pair is
Opus, before → after all fixes (36 each). Python and JavaScript have one
number for the pilot (70, before only), then the same second pair. An empty
cell is none.

"Next" is what the first refusal in a trial led to, over all arms: the right
form at once, a look at the help, the same kind of refusal again, or no
further call. It is read off the next call by a pattern, so take it as rough:
a call that does other things and prints help as well counts as help.

The pairs differ in more than the fixes: 36 trials are few, and most rows are
too small to say that a fix changed them. Refusals that a script hid
(`2>/dev/null`) are not here. In the Opus command line arms 31 of the 33 calls
that guessed a help topic asked for real help in the same call, so most of
those guesses cost little.

`calls.tar.xz` has every call and its output.

### Command line

| typed | CLI | Python | JavaScript | next: at once / help / again / end | answer of the after program | meanings |
| --- | --- | --- | --- | --- | --- | --- |
| `read FILE Orders`, `slide1`, `page0`, `Orders!A1:E5`; `render FILE slide1` | 32→0; 11→0 | 5; 0→0 |  | 14 / 25 / 6 / 3 | accepted now | one; for xlsx the sheet |
| `--sheet Orders` (without `sheet:`) | 3→0; 0→0 | 5; 0→0 | 5; 0→0 | 9 / 1 / 2 / 1 | accepted now | one |
| `--slide 1`, `read({slide:1})` | 4→6; 0→0 | 1; 0→0 | 4; 1→0 | 4 / 10 / 2 / 0 | `not_found`, no hint; JavaScript: `slide is a string` | TWO: the slide with id slide1, or the first in order |
| `visio --help` | 0→0; 3→4 |  |  | 0 / 7 / 0 / 0 | `unknown command`, hint `documentdriver help` | one |
| `view FILE` | 0→0; 1→1 |  |  | 0 / 2 / 0 / 0 | same | TWO: read or render |
| `xlsx validate`, `xlsx schema` | 0→1; 0→0 | 1; 0→0 |  | 2 / 0 / 0 / 0 | `xlsx has no command ...` | one each; no such function |
| `--changed addresses` | 1→0; 0→0 | 1; 0→0 | 1; 0→0 | 3 / 0 / 0 / 0 | `--changed is ids or full` | one: ids |
| `read --detail/--units/--ids/--view` without a slide, page or sheet | 1→0; 0→0 | 3; 1→0 | 5; 1→0 | 9 / 1 / 0 / 1 | `... goes with --slide` | TWO: the only (or first) one, or all |
| `xlsx read --kind names/tables/styles` | 2→1; 0→0 |  | 1; 0→0 | 1 / 1 / 1 / 1 | `not yet supported` | one; not built |
| `xlsx read --detail full` |  |  | 1; 0→0 | 1 / 0 / 0 / 0 | `--detail is styles` | one: styles |
| `vsdx render` without `--page` | 1→3; 0→0 |  |  | 1 / 2 / 0 / 1 | `render needs --page` | TWO: first page, or all |
| `vsdx/docx find` without a query, `vsdx xml` without an address | 2→3; 0→0 | 1; 0→0 |  | 1 / 5 / 0 / 0 | `missing argument` | TWO: list everything, or help |
| `help values ops`, `help op cell.set` | 2→0; 0→0 |  |  | 0 / 2 / 0 / 0 | `help takes one topic` | one: each topic in turn |
| `xml FILE --id slide1/s11`, `xlsx read --range` without a sheet | 1→0; 0→0 |  | 1; 0→0 | 0 / 1 / 0 / 1 | `unknown flag`; `takes a range address` | one; a range without a sheet: TWO if there are several sheets |

### Help topics (what `help <topic>` was asked for)

| typed | CLI | Python | JavaScript | next: at once / help / again / end | answer of the after program | meanings |
| --- | --- | --- | --- | --- | --- | --- |
| docx `comment.resolve` | 4→5; 1→0 |  | 1; 0→0 | 8 / 3 / 0 / 0 | hint has comment.set_status, 4th | one |
| docx `accept`, `reject`, `accept_change`, `reject_change` | 0→0; 1→2 |  |  | 0 / 3 / 0 / 0 | no name in the hint | one: revision.accept, revision.reject |
| docx `table.insert_row(s)`, `table.row.insert` | 0→0; 2→0 |  | 0; 1→0 | 0 / 3 / 0 / 0 | hint has table.*, not row.insert | one: row.insert |
| docx `block.insert`, `content.insert`, `insert` | 1→0; 2→0 |  | 1; 0→0 | 2 / 1 / 1 / 0 | several insert names; none for `insert` | TWO or more: paragraph, text, table |
| docx `footer`, `set_footer`, `add_footer`, `insert_footer`, `header_footer`, `headers` | 0→0; 1→0 |  | 1; 0→0 | 0 / 2 / 0 / 0 | `footer`: hint is right; `set_footer`: none | one: footer.set, header.set; `header_footer`: both |
| docx `replace`, `replace_text`, `text.set` | 1→1; 0→1 |  |  | 2 / 1 / 0 / 0 | no name for `replace` | TWO: text.replace or paragraph.replace |
| docx `table.cell.format`, `cell.set_content`, `comments`, `comment.reply.add` | 0→1; 1→1 |  |  | 2 / 0 / 1 / 0 | hint in part | one each; cell.set_content: paragraph.replace in the cell |
| xlsx `rows.insert`, `rows.delete`, `row.add`, `insertRow(s)` | 1→1; 3→1 |  |  | 4 / 1 / 1 / 0 | `rows.*`: hint is right | one: row.insert, row.delete |
| xlsx `cell.format`, `format.set` | 0→0; 3→1 |  | 1; 0→0 | 4 / 1 / 0 / 0 | hint has other names, NOT range.format | one: range.format |
| xlsx `cells.set`, `range`; operation `column.set` | 1→0; 0→0 |  | 3; 1→0 | 3 / 2 / 0 / 0 | hint: cell.set first | TWO: cell.set or range.set; column.set: column.format |
| xlsx `cf.add`, `cond.add`, `condformat.add`, `conditional.add`, `conditionalformatting` | 0→0; 1→1 |  |  | 0 / 2 / 0 / 0 | no fitting name | one: range.set_conditional_format |
| xlsx `validation`, `set_validation` | 0→0; 0→1 |  |  | 0 / 1 / 0 / 0 | no name | one: range.set_validation |
| vsdx, pptx `connector.add/create`, `add_connector`, `shape.add`, `add_shape`, `connector` | 1→2; 2→0 | 1; 0→0 |  | 0 / 5 / 1 / 0 | vsdx `*.add`: hint is right | one: object.add |
| vsdx `object.style`, `object.format`, `connector.set` | 0→1; 1→0 |  |  | 1 / 1 / 0 / 0 | hint has object.set | one: object.set |
| vsdx `object.connect` | 0→0; 1→0 |  |  | 0 / 1 / 0 / 0 | - | TWO: object.add of a connector, or object.set of its glue |
| vsdx `data.set`, `data.add`, `shape_data.set`, `object.data` | 0→0; 2→0 |  |  | 0 / 2 / 0 / 0 | hint has prop.set among others | TWO: prop.set or prop.add |
| vsdx `page.resize`, `page.orientation`, `page.set_size`, `page.setup` | 0→0; 2→0 |  |  | 1 / 1 / 0 / 0 | hint has page.set, 4th | one: page.set |
| vsdx, pptx `line`, `glue`, `from_glue`, `kind` (fields) | 1→5; 0→0 | 1; 0→0 |  | 6 / 1 / 0 / 0 | no name | TWO: a field of object.add and of object.set |
| pptx `slide.copy`, `object_delete` | 1→0; 0→0 | 0; 1→0 |  | 0 / 2 / 0 / 0 | `slide.copy`: hint has slide.duplicate | one each |

### Plan fields and values

| typed | CLI | Python | JavaScript | next: at once / help / again / end | answer of the after program | meanings |
| --- | --- | --- | --- | --- | --- | --- |
| docx: no `change_mode` | 0→0; 0→1 | 2; 2→2 | 2; 0→1 | 9 / 1 / 0 / 0 | `missing field`, names both values | TWO by design: track or direct; never a default |
| docx: `$n/row:1/cell:1`, `$n_r1c1`, `table:1/row:4/cell:1` for text in a row just inserted; `revision.reject` with a list | 0→0; 2→1 | 0; 1→0 | 0; 0→1 | 4 / 0 / 1 / 0 | `is not a paragraph address`, `unknown plan-local alias` | one if the cell has one paragraph. No form does it in one plan |
| docx `row.insert` with `cells: [...]` | 0→0; 0→1 |  | 0; 1→0 | 0 / 2 / 0 / 0 | `unknown field` | one; not built |
| docx `html` with two paragraphs in one string |  | 1; 0→0 | 3; 0→1 | 4 / 1 / 0 / 0 | `use the list form for several` | one: the list |
| docx `position: start/end` | 0→0; 1→0 |  | 0; 0→1 | 2 / 0 / 0 / 0 | `is not one of before, after` | one: before, after |
| pptx, vsdx glue as a full address: `page0/s3:3`, `slide1/s4:2` | 2→1; 0→1 | 0; 0→1 | 1; 0→0 | 5 / 1 / 0 / 0 | `must name a shape or $name` | one: `s3:3` |
| pptx connector without `from`, though glued |  | 0; 1→0 | 1; 0→0 | 2 / 0 / 0 / 0 | `missing field: from` | one: the glued sites |
| xlsx `row.insert at: Orders!A4` | 0→2; 0→0 |  | 2; 0→0 | 4 / 0 / 0 / 0 | `expected ... whole rows` | one: row 4 |
| xlsx validation `error: "text"`; pptx `line.color: "#000000"` | 2→1; 0→0 |  | 2; 0→0 | 5 / 0 / 0 / 0 | `expected an object, found a string` | one: `{text}`, `{hex}` |
| pptx `line: {width, color: {srgb}, tail: {...}}`; vsdx `line: {hex}` | 0→1; 0→0 | 1; 0→1 |  | 2 / 0 / 1 / 0 | `unknown field`, lists the fields | one: `w`, `hex`, a string; `line.hex`: color.hex |
| xlsx `at: "$s0!A1"`; rule type `cellIs`; docx `occurrence: "1"`; plan as an array | 0→0; 0→1 | 1; 0→0 | 0; 0→2 | 4 / 0 / 0 / 0 | each names the right form | one each |

### SDK methods and arguments

| typed | CLI | Python | JavaScript | next: at once / help / again / end | answer of the after program | meanings |
| --- | --- | --- | --- | --- | --- | --- |
| pptx `doc.find(...)` |  | 3; 5→5 | 2; 3→4 | 8 / 14 / 0 / 0 | `no attribute 'find'`, `is not a function` | one; pptx has no find at all |
| Python `doc.read("page0")` |  | 1; 4→3 |  | 2 / 5 / 0 / 1 | `takes 1 positional argument` | one: page, slide, sheet or range by its form |
| `read(at=...)` |  | 3; 2→1 | 0; 1→0 | 3 / 3 / 0 / 1 | `unexpected keyword argument`; JavaScript lists the options | TWO: a page or slide, or one object on it (both were typed) |
| `read({pretty})`, `read(pretty=)` |  | 1; 0→0 | 9; 0→0 | 8 / 2 / 0 / 0 | lists the options (JavaScript) | one; means nothing in an SDK |
| JavaScript `apply({output/out/o/dryRun})`, `find({regex})` |  |  | 6; 0→0 | 5 / 1 / 0 / 0 | lists the options | one each; the command line's flags |
| JavaScript `d.help()`, `xml({at})` |  |  | 2; 3→0 | 4 / 1 / 0 / 0 | `is not a function`; `address is a string` | one each |
| JavaScript `import {xlsx} from "documentdriver/xlsx"` |  |  | 5; 0→0 | 2 / 3 / 0 / 0 | `does not provide an export named` | one |
| Python `applied.result` |  | 5; 0→0 |  | 1 / 4 / 0 / 0 | `no attribute 'result'` | one: the object itself |
| Python `json.dumps(result)` |  | 3; 2→0 |  | 4 / 1 / 0 / 0 | `not JSON serializable` | one: dict(result) |
| Python `inspect.signature(docx)` |  | 0; 2→4 |  | 2 / 4 / 0 / 0 | `is not a callable object` | TWO: the Plan, or open() |
| Python `object_move(to=, by=)`, `sheet_add(after=)` |  | 1; 1→1 |  | 2 / 1 / 0 / 0 | `by`: suggests dy | one each: x and y, dx and dy; sheet_add: position |

## What the merged program still refuses

Every call of the 496 trials was run again, in order and in the same sandbox,
on the program and packages of 6114a395. No script that ended well then fails
now. Trials with a refusal, then and now, of the Opus arms (36 trials each):

| arm | then | now |
| --- | --- | --- |
| command line, before / after | 27 / 15 | 21 / 11 |
| Python, before / after | 17 / 14 | 14 / 9 |
| JavaScript, before / after | 13 / 10 | 10 / 6 |

An agent answers what it sees, so this says which forms are still refused, not
how often a new trial would type them. `now` counts refusals whose hint has the
right name as well: of the 72 Opus command line trials 32 still have a refusal,
24 of them guessed help topics alone.

Numbers are trials, with those of Opus in brackets. "Fix" is a proposal.

| still refused | CLI | Python | JavaScript | fix |
| --- | --- | --- | --- | --- |
| guessed help topic, one operation named in the hint | 36 (19) | 2 (1) | 1 (0) | print that page, with a first line that says so |
| guessed help topic, several named | 19 (15) | 1 (0) | 7 (1) | the hint is there; nothing more, or the list of the named operations' summaries |
| doc method given an object/keyword for its address (render({slide}), read(at=)) |  | 6 (3) | 8 (2) | take `{slide: ...}` as the place; for an object's address say which method reads it |
| --slide 1 | 10 (0) | 1 (0) | 1 (0) | none: refused on purpose, and the hint now lists the slides |
| a flag that needs --slide/--page/--sheet | 2 (0) | 4 (1) | 6 (1) | name the only slide, page or sheet in the hint, or take it when there is one |
| sheet or range in another form (bare Name, A4 for a row) | 2 (0) | 3 (0) | 6 (0) | take a bare sheet name after `sheet` too, and `Orders!A4` as row 4 |
| render, find, xml without its argument | 10 (0) | 1 (0) |  | the hint lists the pages (render) and the addresses `read` shows (xml) |
| read({pretty}), pretty= |  | 1 (0) | 9 (0) | say that a result needs no `pretty` |
| docx plan without change_mode | 1 (1) | 6 (4) | 3 (1) | none: a choice the caller has to make; the error names both values |
| help on a field, or no name in the hint | 8 (0) | 1 (0) |  | say which operations have the field; `kind` must not suggest `find` |
| apply/find with the command line's flag names |  |  | 6 (0) | name the SDK's own: `save()`, `applyDryRun()`, `ignoreCase` |
| inspect of docx, xlsx |  | 6 (6) |  | `inspect.signature(docx)`: a clearer error is not in our hands; the overview can name `docx.Plan` |
| text into a cell of a new row; row.insert count | 4 (4) | 1 (1) | 1 (1) | `count` 1 when `cells` is given; `$n/row:1/cell:1` answered with `$n_r1c1` |
| string for an object (error, line.color) | 4 (0) |  | 2 (0) | take the string where it can mean one thing: `color: "#000000"`, `error: "text"` |
| applied.result |  | 5 (0) |  | say that the object itself is the result |
| json.dumps(result) |  | 5 (2) |  | say `dict(result)` in the class's help; the error is Python's |
| import {xlsx} from documentdriver/xlsx |  |  | 5 (0) | export the format's own name from its module |
| several paragraphs in one html |  | 1 (0) | 4 (1) | none: the error names the list form |
| xlsx read --kind names, tables, styles | 3 (0) |  | 1 (0) | leave the unsupported kinds out of the help, or build them |
| d.help() on a JavaScript document |  |  | 3 (3) | give the document `help()`, as in Python |
| --changed addresses | 1 (0) | 1 (0) | 1 (0) | none: the error names both values |
| move/add with to=, by=, after= |  | 3 (2) |  | hint: x, y; dx, dy; position |
| view | 2 (2) |  |  | hint: read, or render |
| connector: from left out though glued |  | 1 (1) | 1 (0) | take the glued site as the end |
| position start/end | 1 (1) |  | 1 (1) | none: the error names both values |
| line: width, srgb, hex |  | 2 (1) |  | hint: `w`, `color.hex` |
| glue slide1/s4:2 | 1 (0) |  |  | take the full address |

About 30 more forms are in one trial each. A few are of the replay (ids that
are other ones in a new document), and `render` fails in the sandbox on both
sides, where LibreOffice does not start.
