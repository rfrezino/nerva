---
version: 1
slug: "public-website-index-html"
primary_target: "public-website/index.html"
related_targets: []
---

# Surface brief: public-website/index.html

Mode: Persuade. Visitor: engineers and tech leads (confirmed). Action: try the CLI and give feedback (confirmed). Proof: real code and command output only; no numbers (confirmed). Must show every language feature and decision (all RFCs and ADRs), including tests as a first-class citizen and use cases.

## Direction contract

THESIS: Nerva's RFCs and decisions are drawn as one transit network you can travel: a line per theme, a station per RFC, interchanges where themes meet. It refuses the dark hero-plus-feature-grid page.
OWN-WORLD: Warm off-white map ground, deep navy ink, six flat line colours (red, navy, teal, amber, violet, green), round station ticks with white fill and heavy line-colour ring, interchange stations as joined double ticks, Helvetica-grotesk timetable type with tabular RFC numbers, code in a timetable-panel box.
STORY: A visitor understands in one scroll that Nerva is a language whose design decisions are visible and connected, sees real code per theme, and leaves knowing how to try it.
FIRST VIEWPORT: Left: "Nerva: Code with intent" as the line-map title with one sentence and the Try it action. Right and below: the strip map of six lines with its first stations labelled by real RFC numbers, filling the width; a legend of lines. The map is the page, not a picture beside the copy.
FORM: Metro line diagram, position 3 of my ordered list, seed:62c888569145899f.
SIGNATURE: Hover or focus a station and its line lights while the rest dims; selecting a station opens its timetable entry (RFC, one line, code when real) below.
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
