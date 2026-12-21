package revise

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// mathControl returns the Office Math structure (m:f, m:sSup, m:m, ...)
// whose own revision mark w is: a w:ins or w:del in the m:ctrlPr of the
// structure's properties (CT_MathCtrlIns, CT_MathCtrlDel), which records
// the structure itself as inserted or deleted. It returns nil for any
// other wrapper, and for a mark in an argument's own m:ctrlPr.
func mathControl(w *tree.Node) *tree.Node {
	ctrl := w.Parent()
	if !model.IsLocal(ctrl, "ctrlPr") || model.IsW(ctrl, "ctrlPr") {
		return nil
	}
	props := ctrl.Parent()
	if props == nil {
		return nil
	}
	st := props.Parent()
	if !model.IsElement(st) || props.Local() != st.Local()+"Pr" || props.Space() != st.Space() {
		return nil
	}
	return st
}

// noteMath records the equation (m:oMath) that holds n, so that
// emptiedMath can remove it if settling leaves it without content.
func (s *settler) noteMath(n *tree.Node) {
	for p := n.Parent(); p != nil; p = p.Parent() {
		if model.IsLocal(p, "oMath") && !model.IsW(p, "oMath") {
			// Wrappers are settled in document order, so an equation's
			// come one after another.
			if len(s.maths) == 0 || s.maths[len(s.maths)-1] != p {
				s.maths = append(s.maths, p)
			}
			return
		}
	}
}

// removeControl removes Office Math structure st, whose revision goes
// (an accepted deletion or a rejected insertion of the structure): the
// content of its arguments, a matrix's through its rows, stays in the
// structure's place in order, and the revisions that content carries
// are settled in their turn; the structure, its properties and its
// arguments' own properties go.
func (s *settler) removeControl(st *tree.Node) error {
	promote := func(arg *tree.Node) error {
		for _, c := range slices.Clone(arg.Children()) {
			if !model.IsElement(c) || model.IsLocal(c, "argPr") || model.IsLocal(c, "ctrlPr") {
				continue
			}
			if err := s.h.PutBefore(c, st); err != nil {
				return wrap(err)
			}
		}
		return nil
	}
	for _, c := range slices.Clone(st.Children()) {
		if !model.IsElement(c) || c.Local() == st.Local()+"Pr" {
			continue
		}
		args := []*tree.Node{c}
		if model.IsLocal(c, "mr") {
			args = c.Elements()
		}
		for _, arg := range args {
			if err := promote(arg); err != nil {
				return err
			}
		}
	}
	return s.remove(st)
}

// emptiedMath removes each equation that held a settled revision whose
// content went and is left with no element: an equation deleted whole
// (every run and structure of it under the author's w:del) leaves no
// empty m:oMath, which Word shows as an empty equation box. An
// m:oMathPara left without an equation goes with its last one. An empty
// equation the input had held no such revision and stays.
func (s *settler) emptiedMath(*tree.Node) error {
	for _, eq := range s.maths {
		if !attached(eq) || len(eq.Elements()) != 0 {
			continue
		}
		para := eq.Parent()
		if err := s.remove(eq); err != nil {
			return err
		}
		if model.IsLocal(para, "oMathPara") && !model.IsW(para, "oMathPara") && attached(para) &&
			!slices.ContainsFunc(para.Elements(), func(n *tree.Node) bool { return model.IsLocal(n, "oMath") }) {
			if err := s.remove(para); err != nil {
				return err
			}
		}
	}
	return nil
}
