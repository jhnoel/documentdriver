package ops

// dropDrawing takes the sheet's VML drawing, emptied to xml, off its
// legacyDrawing element, which goes. The part goes with its relationship
// unless the sheet names it another way (legacyDrawingHF): by the same
// relationship, which then stays, or by one of its own.
func (st *commentState) dropDrawing(env *Env, xml string) error {
	named, err := st.s.AttrValuesOutside("legacyDrawing")
	if err != nil {
		return unreadableComments(st.s, err.Error())
	}
	n, err := st.s.RelsTo(st.VMLPart)
	if err != nil {
		return linkRelsErr(err)
	}
	if named[st.VMLRID] || n > 1 {
		if !named[st.VMLRID] {
			if err := st.s.RemoveRel(st.VMLRID); err != nil {
				return err
			}
		}
		err = env.WS.SetPartText(st.VMLPart, xml)
	} else {
		err = st.s.DropRelPart(st.VMLRID, st.VMLPart)
	}
	if err != nil {
		return err
	}
	return st.s.SetElement("legacyDrawing", "")
}
