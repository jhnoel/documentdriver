package edit

import (
	"maps"
	"slices"
	"testing"
)

// TestRevisionRangeMarkerNames: the schema-derived list is the twelve
// revision range markers ruling B56 names, and no bookmark, comment or
// permission range.
func TestRevisionRangeMarkerNames(t *testing.T) {
	want := []string{
		"customXmlDelRangeEnd", "customXmlDelRangeStart", "customXmlInsRangeEnd", "customXmlInsRangeStart",
		"customXmlMoveFromRangeEnd", "customXmlMoveFromRangeStart", "customXmlMoveToRangeEnd", "customXmlMoveToRangeStart",
		"moveFromRangeEnd", "moveFromRangeStart", "moveToRangeEnd", "moveToRangeStart",
	}
	if got := slices.Sorted(maps.Keys(revisionRangeMarkerNames())); !slices.Equal(got, want) {
		t.Errorf("revision range markers %v, want %v", got, want)
	}
}
