# V19 theme

Written by hand for documentdriver (2026-12-15, task vsdx-theme) after
the structure of the Visio-authored corpus files; not Visio-authored.
Members: these plus `../common/document.xml` (as visio/document.xml)
and `../common/app.xml`.

`visio/theme/theme1.xml` is cut down from the Office 2016 theme of
libvisio `src/test/data/blue-box.vsdx` (visio/theme/theme1.xml, the
same fmtScheme, font styles and variation lists as vsdx-js
`tests/Drawing.vsdx`): the colour scheme with vt:bkgnd FFFFFF and two
variation colour schemes (the first monotone, varColor1 5B9BD5; the
second blue-box's), the major and minor Latin face Calibri, the effect
scheme's six fills and six lines, three connector fills and lines, the
font styles and variation style scheme 0; every scheme id is 33. It is
related from the document part (theme relationship) and overridden as
the theme content type.

The page sheet stores ThemeIndex, ColorSchemeIndex, EffectSchemeIndex,
ConnectorSchemeIndex and FontSchemeIndex 33 and VariationColorIndex
and VariationStyleIndex 0. Shapes s1 (PinX 2) and s2 (PinX 4) store
those seven cells as 65534 (the page's), every QuickStyle colour and
matrix 100 (s2's QuickStyleLineMatrix is 1), QuickStyleType and
QuickStyleVariation 0, and LineWeight, LineColor, LinePattern,
FillForegnd, FillPattern and Character row 0 Font and Color as
V="Themed" F="THEMEVAL()", as blue-box's page0/s75 inherits them.

Expected (docs/vsdx-design.md, Theme resolution): s1 fill #5B9BD5
(fill style 4, phClr varColor1; libvisio's blue-box expectation), line
w 0.25 pt (3175 EMU), colour #C8C8C8 (lt1 FEFFFF shade 58%; blue-box
s75's cached LineColor), dash "1", origins fill and line "theme"; text
colour #FEFFFF and face Calibri in the drawing view. s2: line style 1
is phClr tint 20%, so line colour is omitted with "themed value not
derived: colour modifier tint not derived" and w 0.75 pt, dash "1"
are shown.
