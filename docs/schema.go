// Package docs holds the documents that ship inside the program: the
// docx plan JSON Schema, which tools/schemagen generates from the
// operation table (its staleness test keeps the committed file current)
// and `documentdriver docx help schema` prints as committed; and the example
// of each operation, which `help <op>` shows.
package docs

import _ "embed" // for go:embed

// DocxPlanSchema is docx-plan.schema.json, the docx plan JSON Schema
// (draft-07).
//
//go:embed docx-plan.schema.json
var DocxPlanSchema string

// DocxExamples is an example of each docx operation, one JSON object a line.
//
//go:embed examples/docx.jsonl
var DocxExamples string

// PptxExamples is an example of each pptx operation, one JSON object a line.
//
//go:embed examples/pptx.jsonl
var PptxExamples string

// VsdxExamples is an example of each vsdx operation, one JSON object a line.
//
//go:embed examples/vsdx.jsonl
var VsdxExamples string

// XlsxExamples is an example of each xlsx operation, one JSON object a line.
//
//go:embed examples/xlsx.jsonl
var XlsxExamples string
