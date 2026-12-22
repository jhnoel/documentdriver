package docgen

import (
	"errors"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"path/filepath"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/repo"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/pytext"
)

// errorCodes returns the contract's error codes: the values of the
// Code… string constants of internal/cli/errors.go, in source order.
func errorCodes() ([]string, error) {
	root, err := repo.Root()
	if err != nil {
		return nil, err
	}
	file, err := parser.ParseFile(token.NewFileSet(), filepath.Join(root, "internal", "cli", "errors.go"), nil, 0)
	if err != nil {
		return nil, fmt.Errorf("read the error codes: %w", err)
	}
	return codesOf(file)
}

// codesOf returns the values of the constants of file whose name starts
// with Code, in source order. One that is not a string literal is an
// error, and so is a file that has none.
func codesOf(file *ast.File) ([]string, error) {
	var codes []string
	for _, decl := range file.Decls {
		gen, ok := decl.(*ast.GenDecl)
		if !ok || gen.Tok != token.CONST {
			continue
		}
		for _, spec := range gen.Specs {
			vs, ok := spec.(*ast.ValueSpec)
			if !ok {
				continue
			}
			for i, name := range vs.Names {
				if !strings.HasPrefix(name.Name, "Code") {
					continue
				}
				if i >= len(vs.Values) {
					return nil, fmt.Errorf("constant %s has no value of its own", name.Name)
				}
				lit, ok := vs.Values[i].(*ast.BasicLit)
				if !ok || lit.Kind != token.STRING {
					return nil, fmt.Errorf("constant %s is not a string literal", name.Name)
				}
				code, err := strconv.Unquote(lit.Value)
				if err != nil {
					return nil, fmt.Errorf("constant %s: %w", name.Name, err)
				}
				codes = append(codes, code)
			}
		}
	}
	if len(codes) == 0 {
		return nil, errors.New("no error code constants found")
	}
	return codes, nil
}

// errorsModule returns errors.py: one EngineError subclass per code, in
// the order given, and BY_CODE.
func errorsModule(codes []string) (string, error) {
	var all, classes, byCode strings.Builder
	seen := map[string]string{}
	for _, code := range codes {
		class := pytext.Class(code) + "Error"
		if name, err := pytext.Ident(class); err != nil || name != class {
			return "", fmt.Errorf("error code %q gives no class name", code)
		}
		if other, twice := seen[class]; twice {
			return "", fmt.Errorf("error codes %q and %q both give the class %s", other, code, class)
		}
		seen[class] = code
		fmt.Fprintf(&all, "    %s,\n", pytext.Quote(class))
		fmt.Fprintf(&classes, "\n\nclass %s(EngineError):\n%s", class, pytext.Doc("    ", "The program's error code "+code+"."))
		fmt.Fprintf(&byCode, "    %s: %s,\n", pytext.Quote(code), class)
	}
	return marker + pytext.Doc("", `The exceptions by error code: one EngineError subclass per code of the contract.

A call raises the class of its first error. A code this module does not
know raises plain EngineError.`) + `
from typing import Dict, Type

from ._run import EngineError

__all__ = [
    "BY_CODE",
` + all.String() + "]\n" + classes.String() + `

# The class of each error code, in the program's order.
BY_CODE: Dict[str, Type[EngineError]] = {
` + byCode.String() + "}\n", nil
}
