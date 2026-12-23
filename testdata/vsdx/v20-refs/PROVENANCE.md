# V20 references to shapes and pages

Written by hand for documentdriver (2026-12-23) from the schema of
MS-VSDX and the structure of the Visio-authored corpus files; not
Visio-authored. Members: these plus `../common/app.xml`; document.xml is
the common one with a PublishSettings element. Lengths in inches.

Every way this fixture's drawing names a shape or a page:

- page0 (Page-1): s1 FillForegnd `Sheet.6!FillForegnd`; s2 a hyperlink
  to `Page-2`; s3 a group with s4 in it; s6. Its page sheet has
  `Pages[Page-2]!PageBottomMargin` and a Trigger whose RefBy is shape 6.
- page1 (Page-2): s1 a PNG picture (image1.png); s2 an embedded object
  (oleObject1.bin, not a real one); s4 a user cell
  `Pages[Page-1]!Sheet.6!Width`.
- page2 (Page 3): s1 LineWeight `Pages[Page-2]!Sheet.4!LineWeight`,
  EventDblClick `GOTOPAGE("Page-2")`, a hyperlink to `Page-2/Sheet.4`;
  s2 a picture (image2.png) with a hyperlink to page Page-2 of another
  drawing.
- comments.xml: on page0/s6, on page0, on page0/s3, on page1/s4.
- data/recordsets.xml: rows linked to page0/s6 and page1/s4.
- validation.xml: an issue on page0/s6, one on page1.
- windows.xml: a window on page1. document.xml publishes page0, page1.
