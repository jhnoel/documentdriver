package xlsxcli

import (
	"errors"
	"os"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// addressFlag parses the value of flag (--sheet or --range) with
// model.ParseRef, the grammar of read's addresses, and keeps it when ok
// accepts its kind. Any other value is a bad flag value: usage at the
// flag, exit 2 (contract section 2), with message msg and the grammar's
// reason as detail and the sheets of the file as hint. A well-formed address the workbook lacks is left to
// the reader, which reports not_found.
func addressFlag(p *cli.Parsed, flag, msg string, ok func(model.Ref) bool) (model.Ref, error) {
	ref, err := model.ParseRef(p.Get(flag))
	if err == nil && ok(ref) {
		return ref, nil
	}
	e := cli.Errorf(cli.CodeUsage, "--"+flag, "%s", msg)
	if ae, isAddr := errors.AsType[*model.AddressError](err); isAddr {
		e.Detail = ae.Reason
	}
	return model.Ref{}, sheetsHint(p, e)
}

// sheetsHint gives err, the error of a command line that names no sheet or
// names one wrongly, a hint that lists those of the file, when it can be
// read.
func sheetsHint(p *cli.Parsed, err *cli.Error) *cli.Error {
	if input, ioErr := os.ReadFile(p.Args[0]); ioErr == nil { //nolint:gosec // G304: the workbook is the file the caller named
		err.Hint = read.Exist(input)
	}
	return err
}

// sheetFlag checks --sheet for read, find and read --kind comments: the
// sheet name of a sheet:Name address or of the bare name, or "" when
// --sheet is absent. A value with ":" or "!" that is no sheet address (a
// name, table or cell address), and an empty one, are usage at --sheet
// (addressFlag).
func sheetFlag(p *cli.Parsed) (string, error) {
	if !p.Has("sheet") {
		return "", nil
	}
	if v := p.Get("sheet"); v != "" && !strings.ContainsAny(v, ":!") {
		if ref, err := model.ParseRef(model.SheetID(v)); err == nil {
			return ref.Sheet, nil
		}
	}
	ref, err := addressFlag(p, "sheet", "--sheet takes a sheet address: sheet:Budget", func(r model.Ref) bool { return r.Kind == model.RefSheet })
	return ref.Sheet, err
}

// sheetAddress is the address of the sheet sheetFlag returned, "" for none.
func sheetAddress(name string) string {
	if name == "" {
		return ""
	}
	return model.SheetID(name)
}

// placeFlag is the flag read's argument after the file stands for: --sheet
// for a sheet's name or address, --range for any other address.
func placeFlag(arg string) string {
	if strings.ContainsAny(arg, ":!") && !strings.HasPrefix(arg, "sheet:") {
		return "range"
	}
	return "sheet"
}

// rangeFlag checks read's --range: any address of read --range's grammar
// (a sheet-qualified A1 range, name:, table:, table:T/column:C or
// sheet:), nil when --range is absent. A value outside the grammar
// (a bare sheet name, a $, an unqualified cell, an empty value) is usage
// at --range (addressFlag); whether the address resolves to one plain
// range of the workbook is the reader's to say.
func rangeFlag(p *cli.Parsed) error {
	if !p.Has("range") {
		return nil
	}
	_, err := addressFlag(p, "range", "--range takes a range address: Budget!A1:D10", func(model.Ref) bool { return true })
	return err
}
