# Evaluation

- `corpus/`: where the documents of the corpora come from (`*-sources.tsv`)
  and the scripts that fetch them into the gitignored `corpus/`; override
  the place with `PPTX_CORPUS`, `DOCX_CORPUS`, `XLSX_CORPUS` or
  `VSDX_CORPUS`. `corpus/cmd/survey` writes the pptx corpus's
  `manifest.jsonl`, which `make corpus` needs. Documents are never committed.
- `coverage/`: what the pptx readers and codecs cover (`crates/pptx_coverage`).
- `cmd/agentbench`: office tasks for agents on all four formats, each with a
  machine check ([its README](cmd/agentbench/README.md)).
- `surfaces/`: what agents typed that the program refused
  ([its README](surfaces/README.md)).
- `tasks/`: 30 editing tasks over 10 pptx decks, below. `plans/`: a plan for
  most of them, which `make conformance` applies.

The program that ran agents on `tasks/` and graded them (`pptxbench`), the
one for paired docx trials (`docxbench`), the instructions they gave agents
and their Pi extension were part of the Go program and are in the history
(`docs/switch.md`). Nothing grades `tasks/` now.

## Decks

Ten decks, chosen so every diagram kind in the design appears, most tasks
sit on glued connectors (where faithful derivation matters), and the
redistributable web decks carry most of the load.

| Deck (corpus path) | Licence | Slide | Kind | Why |
| --- | --- | --- | --- | --- |
| `web/openwhisk-architecture.pptx` | Apache-2.0 | slide1 | architecture, icon grid | glued elbow connectors into a hub, nested groups of hexagon gear icons, pictures, empty space below for authoring |
| `web/spade-standards-roadmap.pptx` | CC-BY-4.0 | slide7, slide3 | architecture (UML-style) | slide7: boxes joined by glued straight and elbow connectors with markers, the densest connect/insert target; slide3: free space beside a framed diagram |
| `web/elixir-greece-timeline.pptx` | CC-BY-4.0 | slide2 | timeline | year labels with uneven spacing, grouped milestone boxes with glued leader lines, one box off the slide |
| `web/healthdcat-workflow.pptx` | CC-BY-4.0 | slide4 | process graphic | seven numbered steps joined by loose arrow shapes (not connectors), labels off-centre, a free strip for a timeline |
| `web/hpc-assistant-flow.pptx` | CC-BY-4.0 | slide8 | process flow | five step cards, one off-colour card, one misaligned joiner line |
| `repos/apache-poi/.../aascu.org_workarea_downloadasset.aspx_id=5864.pptx` | Apache-2.0 (POI test data) | slide33 | hub / concept map | circles and satellite ovals with glued straight connectors at ellipse sites, flowchart-merge triangles |
| `repos/apache-poi/.../aascu.org_hbcu_leadershipsummit_cooper_.pptx` | Apache-2.0 (POI test data) | slide11 | flowchart | mostly unglued arrows, four boxes sharing one name (ids are the only unique handle) |
| `repos/apache-poi/.../customGeo.pptx` | Apache-2.0 (POI test data) | slide6 | org chart | SmartArt converted to a group of freeforms, plus preset callouts |
| `repos/libreoffice-core/sd/qa/unit/data/pptx/connectors.pptx` | MPL-2.0 (LibreOffice test data) | slide1 | connector topology | elbow connectors at every site of a rect, triangle and ellipse |
| `repos/libreoffice-core/sd/qa/unit/data/pptx/slide-sections.pptx` | MPL-2.0 (LibreOffice test data) | slide1 | numbered graphic | big custom-geometry numerals 1, 2, 3 to imitate in a freeform |

Not used: `dementia-policy-timeline` (no glue, text-heavy), `hra-vasculature`
(a stress case, not a business diagram), `hpc` slide 3 and others that
repeat what is above, `typical.pptx` slide 14 and `077 grouped shape.pptx`
(little diagram structure on the slide).

## Tasks

| Task | Type | Deck | Slide | Instruction |
| --- | --- | --- | --- | --- |
| `id-aa33-teachers-links` | identify | aascu-5864 | slide33 | Which ovals are linked to the 'Teachers' circle by connectors? |
| `id-cg6-topics-callout` | identify | customGeo | slide6 | Which callout bubble explains the 'Topics' level of the chart? |
| `id-co11-studying-target` | identify | aascu-cooper | slide11 | Which box does the arrow leaving 'Too little studying' point to? |
| `id-ow-gateway` | identify | openwhisk-architecture | slide1 | Which object is the rounded box in the middle that all four event-source connectors run into? |
| `id-ow-python` | identify | openwhisk-architecture | slide1 | Which picture is the Python logo among the runtime gears? |
| `id-sp7-twin-links` | identify | spade-standards-roadmap | slide7 | Which connectors are attached to the green 'Digital twin' box? |
| `rs-aa33-triangles` | restyle | aascu-5864 | slide33 | Fill the five large 'Goals, Strategies, Policies…' triangles inside the big circles with accent 4. Leave the small triangles alone. |
| `rs-cg6-callouts` | restyle | customGeo | slide6 | Fill the three blue callout bubbles with accent 2. |
| `rs-hpc8-answer-card` | restyle | hpc-assistant-flow | slide8 | Make the 'Answer' card the same purple as the other four step cards. |
| `rs-ow-source-links` | restyle | openwhisk-architecture | slide1 | Make the four connectors that run from the event sources into the central box 2 pt red (FF0000) lines. |
| `rs-sp7-white-boxes` | restyle | spade-standards-roadmap | slide7 | Fill every white labelled box in the diagram with accent 2. Leave the green boxes, the small triangle and diamond markers and the text labels as they are. |
| `mv-el2-offslide-box` | move | elixir-greece-timeline | slide2 | The '2nd All-Hands meeting' box runs off the right edge of the slide. Move it left so its right edge is 12 pt inside the slide edge, at the same height, and keep its leader line attached to it and running straight up to the timeline bar. |
| `mv-el2-year-labels` | move | elixir-greece-timeline | slide2 | Space the ten year labels under the timeline evenly from 2011 to 2020: leave the 2011 and 2020 labels where they are, give all ten the same top as the 2011 label, and do not resize them. |
| `mv-hd4-center-labels` | move | healthdcat-workflow | slide4 | Centre each step's label horizontally under its numbered square. Do not change the labels' height, size or vertical position. |
| `mv-hpc8-level-dash` | move | hpc-assistant-flow | slide8 | The little joining line between 'Ollama + RAG' and 'Answer' sits lower than the other three joiners. Move it up to the same height as them without changing its length or horizontal position. |
| `mv-sp7-top-row` | move | spade-standards-roadmap | slide7 | Align the tops of the three boxes in the top row (Observation data, Characteristic or property, Observable entity) with the top of 'Observation data', and keep every connector attached. |
| `cn-aa33-employers-peers` | connect | aascu-5864 | slide33 | Link the 'Employers' circle to the 'Peers' circle with a straight line from Employers' right side to Peers' left side, glued at both ends and styled like the other links (2 pt, the same blue). |
| `cn-co11-attach-arrow` | connect | aascu-cooper | slide11 | The arrow from 'Work/Loan Burden' to 'Stress' is not attached to either box. Attach it so it runs from the right side of 'Work/Loan Burden' to the left side of 'Stress', keeping its arrowhead at 'Stress'. |
| `cn-hd4-step1-step2` | connect | healthdcat-workflow | slide4 | Replace the loose arrow between square 1 and square 2 with a connector glued to the right side of square 1 and the left side of square 2, with the arrowhead at square 2. |
| `cn-lc1-square-circle` | connect | connectors | slide1 | Connect the square to the circle with an elbow connector that leaves the bottom of the square and enters the top of the circle, glued at both ends. |
| `cn-sp7-physical-digital` | connect | spade-standards-roadmap | slide7 | Draw a straight arrow from the right side of 'Physical Interface' to the left side of 'Digital Interface', glued at both ends, with the arrowhead at 'Digital Interface'. |
| `in-aa33-mentoring` | insert | aascu-5864 | slide33 | Add a new oval labelled 'Mentoring Programs' and link it to the 'Community' circle with a straight connector glued at both ends, styled like the other links (2 pt, the same blue). |
| `in-ow-webhooks` | insert | openwhisk-architecture | slide1 | Add a fifth event source: a box labelled 'Webhooks' below the bottom antenna, joined to the central box by an elbow connector glued to the box and to the central box's left side, like the other four sources. |
| `in-sp7-sync` | insert | spade-standards-roadmap | slide7 | Split the 'twinned with' link between 'Digital twin' and 'Target entity' with a small box labelled 'Sync': Digital twin → Sync → Target entity, both connectors glued at both ends, arrowhead at 'Target entity'. |
| `in-sp7-twin-model` | insert | spade-standards-roadmap | slide7 | Insert a box labelled 'Twin model' on the link from 'Digital twin' to 'Interface', so the path becomes Digital twin → Twin model → Interface. Both connectors must be glued at both ends, with the arrowhead at 'Interface'. |
| `au-hd4-quarters` | author | healthdcat-workflow | slide4 | In the strip between the three panels and the footnote, add a horizontal timeline: one straight line with four evenly spaced circular milestone dots on it, labelled Q1, Q2, Q3 and Q4 from left to right. |
| `au-ow-chevrons` | author | openwhisk-architecture | slide1 | Below the diagram, draw a five-step chevron process reading Event, Trigger, Rule, Action, Result from left to right: equal-sized chevrons on one line, evenly spaced. |
| `au-sp3-orgchart` | author | spade-standards-roadmap | slide3 | In the empty space under the SPADE logo, draw a small org chart: a 'Coordinator' box on top and two boxes, 'Partners' and 'Users', side by side beneath it, each joined to the Coordinator by a connector glued from the bottom of the Coordinator to the top of the child. |
| `ff-sp7-callout` | freeform | spade-standards-roadmap | slide7 | Draw a freeform speech-bubble callout reading 'Core concept' in the empty area below the 'uses' label, with its tail pointing up at the 'Digital twin' box. Make it a single custom shape, not a preset callout. |
| `ff-ss1-numeral-four` | freeform | slide-sections | slide1 | In the empty space at the bottom left of the slide, draw an outline numeral 4 as a single freeform shape, in the same style as the big 1, 2 and 3 (a filled custom shape tracing the outline, no text). |

Six Identify, five Restyle, five Move and align, five Connect, four Insert,
three Author, two Freeform. The labelled answers and target ids are in
each `task.json` (`answer`, `targets`, `notes`), labelled from LibreOffice
renders with `pptx render --overlay ids` and `pptx read`.

`task.json` fields: `id`, `type` (identify, restyle, move, connect, insert,
author, freeform), `category`, `deck` (`path` relative to the corpus root,
`sha256`, `licence`), `slide` (part name; part names never shift),
`instruction`, `targets` (input object ids the task may change or delete),
`max_new` (new objects allowed; -1 any), `checks`, `answer.ids`
(Identify), `rubric`, `notes` (authoring notes, not shown).

An agent must never see `task.json` or `rubric.md`: they hold the labelled
answers and the target ids.
