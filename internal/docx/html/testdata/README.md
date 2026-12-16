# HTML input test data

`refused.json` lists html inputs the docx tool refuses, each with the
sentence of `docs/contract.md`, section 7, it breaks (`refused_test.go`
names the sentences) and the surfaces that refuse it: `t` the parsed
tree, `f` html in a plan (`ParseFragment`), `d` the document `create` takes. The inputs come
from the sources, tests, skills and docs of docxdriver 0.5.2 (commit
1ffb0d7, MIT, `testdata/docx/LICENSE-docxdriver`), with hand-written
cases and mutations (truncation, deletion, duplication). `TestRefusedHTML`
checks them here, and `internal/docx/apply` and `internal/docx/create`
check them through their commands.
