package ops

// refuseShared is unreadable_target at at when a source other than the
// sheet has a relationship to one of parts (the parts an op is about to
// change, "" for none): another sheet shows the same comments or shapes,
// and an edit for one would change or remove the other's.
func (st *commentState) refuseShared(parts ...string) error {
	for _, p := range parts {
		if p == "" {
			continue
		}
		shared, err := st.s.PartShared(p)
		if err != nil {
			return linkRelsErr(err)
		}
		if shared {
			return unreadableComments(st.s, "the part "+p+" belongs to another sheet too")
		}
	}
	return nil
}
