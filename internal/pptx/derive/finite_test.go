package derive

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
)

// TestPlaceFinite checks that an object is placed while its groups'
// numbers are finite, and refused with ErrNotFinite when they overflow.
func TestPlaceFinite(t *testing.T) {
	g := GroupXfrm{Xfrm: Xfrm{W: 9e18, H: 9e18}, ChW: 1, ChH: 1}
	p := Root
	for n := 1; n <= 20; n++ {
		var err error
		if p, err = p.Child(g); err != nil {
			t.Fatal(err)
		}
		_, err = Place(xf(1, 1, 1, 1), p)
		if n < 17 && err != nil || n >= 17 && !errors.Is(err, ErrNotFinite) {
			t.Errorf("level %d: %v", n, err)
		}
	}
}

// customOf is a custom geometry with one guide, one site and one path
// point.
func customOf(gd string, site [3]string, pt [2]string) CustomGeom {
	return CustomGeom{
		Gd:    []Adjust{{Name: "g", Fmla: gd}},
		Cxn:   [][3]string{site},
		Paths: []CustomPath{{Cmds: []CustomCmd{{Op: "moveTo", Pts: [][2]string{pt}}}}},
	}
}

// TestGuidesAndPointsFinite checks that a guide literal, a guide's result
// and a derived point are finite numbers or an error.
func TestGuidesAndPointsFinite(t *testing.T) {
	at := [3]string{"0", "1", "2"}
	check := func(err error, want string) {
		t.Helper()
		if err == nil || err.Error() != want {
			t.Errorf("error %v, want %s", err, want)
		}
	}
	if p, err := CustomPaths(customOf("val 1", at, [2]string{"g", "2"}), 10, 10, 1, 1, FormatNum); err != nil || p[0].D != "M 1 2" {
		t.Errorf("finite path: %v, %v", p, err)
	}
	for _, c := range []struct {
		gd   string
		pt   [2]string
		kx   float64
		want string
	}{
		{"*/ 1e308 1e308 1", [2]string{"1", "2"}, 1, `guide g: "*/ 1e308 1e308 1": result is not finite`},
		{"val inf", [2]string{"1", "2"}, 1, `guide g: unknown guide "inf"`},
		{"val 1", [2]string{"nan", "2"}, 1, `unknown guide "nan"`},
		{"val 1", [2]string{"1e308", "2"}, 100, "path 0: point is not finite"},
	} {
		_, err := CustomPaths(customOf(c.gd, at, c.pt), 10, 10, c.kx, 1, FormatNum)
		check(err, c.want)
	}
	big := geom.Scale(1e10, 1)
	for _, c := range []struct {
		site [3]string
		want string
	}{
		{[3]string{"0", "inf", "2"}, `site 0: unknown guide "inf"`},
		{[3]string{"nan", "1", "2"}, `site 0: unknown guide "nan"`},
		{[3]string{"0", "1e308", "2"}, "site 0: point is not finite"},
	} {
		_, err := CustomSites(customOf("val 1", c.site, [2]string{"1", "2"}), 10, 10, big)
		check(err, c.want)
	}
	_, err := ShowCustom(customOf("val 1", [3]string{"0", "9000000000000000000", "2"}, [2]string{"1", "2"}), 1e300, 1)
	check(err, `site 0: coordinate "9000000000000000000" is not finite`)
	_, err = ConnectorGeom("bentConnector3", []Adjust{{Name: "adj1", Fmla: "val 1e306"}}, 10, 10, big)
	check(err, "bentConnector3: point is not finite")
}
