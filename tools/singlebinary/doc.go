// Package singlebinary holds the check that the one program behaves as
// the four it replaced (docx, pptx, xlsx and vsdx before `documentdriver
// <format> <command>`). It is test-only and dev-only, kept for one
// release after the change and then removed with the reason recorded in
// docs/design.md.
//
// It needs the four old binaries, built at the commit before the change:
//
//	git archive 9f573f26 | tar -x -C <src>
//	(cd <src> && for t in docx pptx xlsx vsdx; do CGO_ENABLED=0 go build \
//	  -trimpath -ldflags "-X main.version=9.9.9" -o <old>/$t ./cmd/$t; done)
//	SINGLE_BINARY_OLD=<old> go test -count=1 -timeout 1h -v ./tools/singlebinary
//
// PPTX_CORPUS, DOCX_CORPUS, XLSX_CORPUS, VSDX_CORPUS and DOCXDRIVER_REPO
// add documents and plans. Without SINGLE_BINARY_OLD the check skips.
package singlebinary
