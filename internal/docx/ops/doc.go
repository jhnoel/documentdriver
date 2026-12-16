// Package ops is the docx plan grammar of the agent contract
// (docs/contract.md, section 3): its 43 operations, how a plan is parsed,
// validated and normalised, and its canonical JSON.
//
// The operation table (Ops) has one entry per operation, defined in the
// operation's own file, run_<name>.go, beside its fields (a Spec struct
// whose tags give the contract's field name, default, plan enum, the
// WordprocessingML simple type a stored value must satisfy, and doc
// text) and its Run. An entry holds the validation rules, the
// change-mode class and how direct mode is made. tools/schemagen
// generates the plan JSON Schema and the operation reference
// (docs/docx-plan.md) from the table.
//
// NewPlan builds a plan from Go values. Plans are JSON only: the docx
// CLI does not read TOML.
package ops
