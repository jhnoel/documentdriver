// Extracted from ECMA-376's presetShapeDefinitions.xml, the copy in
// LibreOffice core at the commit eval/corpus/fetch.sh pins:
// https://raw.githubusercontent.com/LibreOffice/core/83d264f2f0a6f2944d524c9a55cb2a0764d12255/oox/source/drawingml/customshapes/presetShapeDefinitions.xml
// It has no generator now (docs/rust-port.md).

use crate::*;

/// presetTable holds the tabulated presets, sorted by name.
pub(crate) static PRESET_TABLE: &[(&str, PresetDef)] = &[
    (
        "bentConnector2",
        PresetDef {
            av: &[],
            gd: &[],
            cxn: &[],
            paths: &[&[&[["l", "t"]], &[["r", "t"]], &[["r", "b"]]]],
        },
    ),
    (
        "bentConnector3",
        PresetDef {
            av: &[Guide { name: "adj1", fmla: "val 50000" }],
            gd: &[Guide { name: "x1", fmla: "*/ w adj1 100000" }],
            cxn: &[],
            paths: &[&[&[["l", "t"]], &[["x1", "t"]], &[["x1", "b"]], &[["r", "b"]]]],
        },
    ),
    (
        "bentConnector4",
        PresetDef {
            av: &[Guide { name: "adj1", fmla: "val 50000" }, Guide { name: "adj2", fmla: "val 50000" }],
            gd: &[Guide { name: "x1", fmla: "*/ w adj1 100000" }, Guide { name: "x2", fmla: "+/ x1 r 2" }, Guide { name: "y2", fmla: "*/ h adj2 100000" }, Guide { name: "y1", fmla: "+/ t y2 2" }],
            cxn: &[],
            paths: &[&[&[["l", "t"]], &[["x1", "t"]], &[["x1", "y2"]], &[["r", "y2"]], &[["r", "b"]]]],
        },
    ),
    (
        "bentConnector5",
        PresetDef {
            av: &[Guide { name: "adj1", fmla: "val 50000" }, Guide { name: "adj2", fmla: "val 50000" }, Guide { name: "adj3", fmla: "val 50000" }],
            gd: &[Guide { name: "x1", fmla: "*/ w adj1 100000" }, Guide { name: "x3", fmla: "*/ w adj3 100000" }, Guide { name: "x2", fmla: "+/ x1 x3 2" }, Guide { name: "y2", fmla: "*/ h adj2 100000" }, Guide { name: "y1", fmla: "+/ t y2 2" }, Guide { name: "y3", fmla: "+/ b y2 2" }],
            cxn: &[],
            paths: &[&[&[["l", "t"]], &[["x1", "t"]], &[["x1", "y2"]], &[["x3", "y2"]], &[["x3", "b"]], &[["r", "b"]]]],
        },
    ),
    (
        "can",
        PresetDef {
            av: &[Guide { name: "adj", fmla: "val 25000" }],
            gd: &[Guide { name: "maxAdj", fmla: "*/ 50000 h ss" }, Guide { name: "a", fmla: "pin 0 adj maxAdj" }, Guide { name: "y1", fmla: "*/ ss a 200000" }, Guide { name: "y2", fmla: "+- y1 y1 0" }, Guide { name: "y3", fmla: "+- b 0 y1" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "y2" }, CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "curvedConnector2",
        PresetDef {
            av: &[],
            gd: &[],
            cxn: &[],
            paths: &[&[&[["l", "t"]], &[["wd2", "t"], ["r", "hd2"], ["r", "b"]]]],
        },
    ),
    (
        "curvedConnector3",
        PresetDef {
            av: &[Guide { name: "adj1", fmla: "val 50000" }],
            gd: &[Guide { name: "x2", fmla: "*/ w adj1 100000" }, Guide { name: "x1", fmla: "+/ l x2 2" }, Guide { name: "x3", fmla: "+/ r x2 2" }, Guide { name: "y3", fmla: "*/ h 3 4" }],
            cxn: &[],
            paths: &[&[&[["l", "t"]], &[["x1", "t"], ["x2", "hd4"], ["x2", "vc"]], &[["x2", "y3"], ["x3", "b"], ["r", "b"]]]],
        },
    ),
    (
        "curvedConnector4",
        PresetDef {
            av: &[Guide { name: "adj1", fmla: "val 50000" }, Guide { name: "adj2", fmla: "val 50000" }],
            gd: &[Guide { name: "x2", fmla: "*/ w adj1 100000" }, Guide { name: "x1", fmla: "+/ l x2 2" }, Guide { name: "x3", fmla: "+/ r x2 2" }, Guide { name: "x4", fmla: "+/ x2 x3 2" }, Guide { name: "x5", fmla: "+/ x3 r 2" }, Guide { name: "y4", fmla: "*/ h adj2 100000" }, Guide { name: "y1", fmla: "+/ t y4 2" }, Guide { name: "y2", fmla: "+/ t y1 2" }, Guide { name: "y3", fmla: "+/ y1 y4 2" }, Guide { name: "y5", fmla: "+/ b y4 2" }],
            cxn: &[],
            paths: &[&[&[["l", "t"]], &[["x1", "t"], ["x2", "y2"], ["x2", "y1"]], &[["x2", "y3"], ["x4", "y4"], ["x3", "y4"]], &[["x5", "y4"], ["r", "y5"], ["r", "b"]]]],
        },
    ),
    (
        "curvedConnector5",
        PresetDef {
            av: &[Guide { name: "adj1", fmla: "val 50000" }, Guide { name: "adj2", fmla: "val 50000" }, Guide { name: "adj3", fmla: "val 50000" }],
            gd: &[Guide { name: "x3", fmla: "*/ w adj1 100000" }, Guide { name: "x6", fmla: "*/ w adj3 100000" }, Guide { name: "x1", fmla: "+/ x3 x6 2" }, Guide { name: "x2", fmla: "+/ l x3 2" }, Guide { name: "x4", fmla: "+/ x3 x1 2" }, Guide { name: "x5", fmla: "+/ x6 x1 2" }, Guide { name: "x7", fmla: "+/ x6 r 2" }, Guide { name: "y4", fmla: "*/ h adj2 100000" }, Guide { name: "y1", fmla: "+/ t y4 2" }, Guide { name: "y2", fmla: "+/ t y1 2" }, Guide { name: "y3", fmla: "+/ y1 y4 2" }, Guide { name: "y5", fmla: "+/ b y4 2" }, Guide { name: "y6", fmla: "+/ y5 y4 2" }, Guide { name: "y7", fmla: "+/ y5 b 2" }],
            cxn: &[],
            paths: &[&[&[["l", "t"]], &[["x2", "t"], ["x3", "y2"], ["x3", "y1"]], &[["x3", "y3"], ["x4", "y4"], ["x1", "y4"]], &[["x5", "y4"], ["x6", "y6"], ["x6", "y5"]], &[["x6", "y7"], ["x7", "b"], ["r", "b"]]]],
        },
    ),
    (
        "diamond",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "ir", fmla: "*/ w 3 4" }, Guide { name: "ib", fmla: "*/ h 3 4" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "ellipse",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "idx", fmla: "cos wd2 2700000" }, Guide { name: "idy", fmla: "sin hd2 2700000" }, Guide { name: "il", fmla: "+- hc 0 idx" }, Guide { name: "ir", fmla: "+- hc idx 0" }, Guide { name: "it", fmla: "+- vc 0 idy" }, Guide { name: "ib", fmla: "+- vc idy 0" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "3cd4", x: "il", y: "it" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "il", y: "ib" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "cd4", x: "ir", y: "ib" }, CxnDef { ang: "0", x: "r", y: "vc" }, CxnDef { ang: "3cd4", x: "ir", y: "it" }],
            paths: &[],
        },
    ),
    (
        "flowChartAlternateProcess",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "x2", fmla: "+- r 0 ssd6" }, Guide { name: "y2", fmla: "+- b 0 ssd6" }, Guide { name: "il", fmla: "*/ ssd6 29289 100000" }, Guide { name: "ir", fmla: "+- r 0 il" }, Guide { name: "ib", fmla: "+- b 0 il" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "flowChartConnector",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "idx", fmla: "cos wd2 2700000" }, Guide { name: "idy", fmla: "sin hd2 2700000" }, Guide { name: "il", fmla: "+- hc 0 idx" }, Guide { name: "ir", fmla: "+- hc idx 0" }, Guide { name: "it", fmla: "+- vc 0 idy" }, Guide { name: "ib", fmla: "+- vc idy 0" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "3cd4", x: "il", y: "it" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "il", y: "ib" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "cd4", x: "ir", y: "ib" }, CxnDef { ang: "0", x: "r", y: "vc" }, CxnDef { ang: "3cd4", x: "ir", y: "it" }],
            paths: &[],
        },
    ),
    (
        "flowChartDecision",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "ir", fmla: "*/ w 3 4" }, Guide { name: "ib", fmla: "*/ h 3 4" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "flowChartDocument",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "y1", fmla: "*/ h 17322 21600" }, Guide { name: "y2", fmla: "*/ h 20172 21600" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "y2" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "flowChartInputOutput",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "x3", fmla: "*/ w 2 5" }, Guide { name: "x4", fmla: "*/ w 3 5" }, Guide { name: "x5", fmla: "*/ w 4 5" }, Guide { name: "x6", fmla: "*/ w 9 10" }],
            cxn: &[CxnDef { ang: "3cd4", x: "x4", y: "t" }, CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "wd10", y: "vc" }, CxnDef { ang: "cd4", x: "x3", y: "b" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "x6", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "flowChartMagneticDisk",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "y3", fmla: "*/ h 5 6" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "hd3" }, CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "flowChartPredefinedProcess",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "x2", fmla: "*/ w 7 8" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "flowChartProcess",
        PresetDef {
            av: &[],
            gd: &[],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "flowChartPunchedTape",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "y2", fmla: "*/ h 9 10" }, Guide { name: "ib", fmla: "*/ h 4 5" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "hd10" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "y2" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "flowChartTerminator",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "il", fmla: "*/ w 1018 21600" }, Guide { name: "ir", fmla: "*/ w 20582 21600" }, Guide { name: "it", fmla: "*/ h 3163 21600" }, Guide { name: "ib", fmla: "*/ h 18437 21600" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "hexagon",
        PresetDef {
            av: &[Guide { name: "adj", fmla: "val 25000" }, Guide { name: "vf", fmla: "val 115470" }],
            gd: &[Guide { name: "maxAdj", fmla: "*/ 50000 w ss" }, Guide { name: "a", fmla: "pin 0 adj maxAdj" }, Guide { name: "shd2", fmla: "*/ hd2 vf 100000" }, Guide { name: "x1", fmla: "*/ ss a 100000" }, Guide { name: "x2", fmla: "+- r 0 x1" }, Guide { name: "dy1", fmla: "sin shd2 3600000" }, Guide { name: "y1", fmla: "+- vc 0 dy1" }, Guide { name: "y2", fmla: "+- vc dy1 0" }, Guide { name: "q1", fmla: "*/ maxAdj -1 2" }, Guide { name: "q2", fmla: "+- a q1 0" }, Guide { name: "q3", fmla: "?: q2 4 2" }, Guide { name: "q4", fmla: "?: q2 3 2" }, Guide { name: "q5", fmla: "?: q2 q1 0" }, Guide { name: "q6", fmla: "+/ a q5 q1" }, Guide { name: "q7", fmla: "*/ q6 q4 -1" }, Guide { name: "q8", fmla: "+- q3 q7 0" }, Guide { name: "il", fmla: "*/ w q8 24" }, Guide { name: "it", fmla: "*/ h q8 24" }, Guide { name: "ir", fmla: "+- r 0 il" }, Guide { name: "ib", fmla: "+- b 0 it" }],
            cxn: &[CxnDef { ang: "0", x: "r", y: "vc" }, CxnDef { ang: "cd4", x: "x2", y: "y2" }, CxnDef { ang: "cd4", x: "x1", y: "y2" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "3cd4", x: "x1", y: "y1" }, CxnDef { ang: "3cd4", x: "x2", y: "y1" }],
            paths: &[],
        },
    ),
    (
        "line",
        PresetDef {
            av: &[],
            gd: &[],
            cxn: &[],
            paths: &[&[&[["l", "t"]], &[["r", "b"]]]],
        },
    ),
    (
        "octagon",
        PresetDef {
            av: &[Guide { name: "adj", fmla: "val 29289" }],
            gd: &[Guide { name: "a", fmla: "pin 0 adj 50000" }, Guide { name: "x1", fmla: "*/ ss a 100000" }, Guide { name: "x2", fmla: "+- r 0 x1" }, Guide { name: "y2", fmla: "+- b 0 x1" }, Guide { name: "il", fmla: "*/ x1 1 2" }, Guide { name: "ir", fmla: "+- r 0 il" }, Guide { name: "ib", fmla: "+- b 0 il" }],
            cxn: &[CxnDef { ang: "0", x: "r", y: "x1" }, CxnDef { ang: "0", x: "r", y: "y2" }, CxnDef { ang: "cd4", x: "x2", y: "b" }, CxnDef { ang: "cd4", x: "x1", y: "b" }, CxnDef { ang: "cd2", x: "l", y: "y2" }, CxnDef { ang: "cd2", x: "l", y: "x1" }, CxnDef { ang: "3cd4", x: "x1", y: "t" }, CxnDef { ang: "3cd4", x: "x2", y: "t" }],
            paths: &[],
        },
    ),
    (
        "parallelogram",
        PresetDef {
            av: &[Guide { name: "adj", fmla: "val 25000" }],
            gd: &[Guide { name: "maxAdj", fmla: "*/ 100000 w ss" }, Guide { name: "a", fmla: "pin 0 adj maxAdj" }, Guide { name: "x1", fmla: "*/ ss a 200000" }, Guide { name: "x2", fmla: "*/ ss a 100000" }, Guide { name: "x6", fmla: "+- r 0 x1" }, Guide { name: "x5", fmla: "+- r 0 x2" }, Guide { name: "x3", fmla: "*/ x5 1 2" }, Guide { name: "x4", fmla: "+- r 0 x3" }, Guide { name: "il", fmla: "*/ wd2 a maxAdj" }, Guide { name: "q1", fmla: "*/ 5 a maxAdj" }, Guide { name: "q2", fmla: "+/ 1 q1 12" }, Guide { name: "il", fmla: "*/ q2 w 1" }, Guide { name: "it", fmla: "*/ q2 h 1" }, Guide { name: "ir", fmla: "+- r 0 il" }, Guide { name: "ib", fmla: "+- b 0 it" }, Guide { name: "q3", fmla: "*/ h hc x2" }, Guide { name: "y1", fmla: "pin 0 q3 h" }, Guide { name: "y2", fmla: "+- b 0 y1" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "y2" }, CxnDef { ang: "3cd4", x: "x4", y: "t" }, CxnDef { ang: "0", x: "x6", y: "vc" }, CxnDef { ang: "cd4", x: "x3", y: "b" }, CxnDef { ang: "cd4", x: "hc", y: "y1" }, CxnDef { ang: "cd2", x: "x1", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "rect",
        PresetDef {
            av: &[],
            gd: &[],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "roundRect",
        PresetDef {
            av: &[Guide { name: "adj", fmla: "val 16667" }],
            gd: &[Guide { name: "a", fmla: "pin 0 adj 50000" }, Guide { name: "x1", fmla: "*/ ss a 100000" }, Guide { name: "x2", fmla: "+- r 0 x1" }, Guide { name: "y2", fmla: "+- b 0 x1" }, Guide { name: "il", fmla: "*/ x1 29289 100000" }, Guide { name: "ir", fmla: "+- r 0 il" }, Guide { name: "ib", fmla: "+- b 0 il" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "r", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "rtTriangle",
        PresetDef {
            av: &[],
            gd: &[Guide { name: "it", fmla: "*/ h 7 12" }, Guide { name: "ir", fmla: "*/ w 7 12" }, Guide { name: "ib", fmla: "*/ h 11 12" }],
            cxn: &[CxnDef { ang: "3cd4", x: "l", y: "t" }, CxnDef { ang: "cd2", x: "l", y: "vc" }, CxnDef { ang: "cd4", x: "l", y: "b" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "cd4", x: "r", y: "b" }, CxnDef { ang: "0", x: "hc", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "straightConnector1",
        PresetDef {
            av: &[],
            gd: &[],
            cxn: &[],
            paths: &[&[&[["l", "t"]], &[["r", "b"]]]],
        },
    ),
    (
        "trapezoid",
        PresetDef {
            av: &[Guide { name: "adj", fmla: "val 25000" }],
            gd: &[Guide { name: "maxAdj", fmla: "*/ 50000 w ss" }, Guide { name: "a", fmla: "pin 0 adj maxAdj" }, Guide { name: "x1", fmla: "*/ ss a 200000" }, Guide { name: "x2", fmla: "*/ ss a 100000" }, Guide { name: "x3", fmla: "+- r 0 x2" }, Guide { name: "x4", fmla: "+- r 0 x1" }, Guide { name: "il", fmla: "*/ wd3 a maxAdj" }, Guide { name: "it", fmla: "*/ hd3 a maxAdj" }, Guide { name: "ir", fmla: "+- r 0 il" }],
            cxn: &[CxnDef { ang: "3cd4", x: "hc", y: "t" }, CxnDef { ang: "cd2", x: "x1", y: "vc" }, CxnDef { ang: "cd4", x: "hc", y: "b" }, CxnDef { ang: "0", x: "x4", y: "vc" }],
            paths: &[],
        },
    ),
    (
        "triangle",
        PresetDef {
            av: &[Guide { name: "adj", fmla: "val 50000" }],
            gd: &[Guide { name: "a", fmla: "pin 0 adj 100000" }, Guide { name: "x1", fmla: "*/ w a 200000" }, Guide { name: "x2", fmla: "*/ w a 100000" }, Guide { name: "x3", fmla: "+- x1 wd2 0" }],
            cxn: &[CxnDef { ang: "3cd4", x: "x2", y: "t" }, CxnDef { ang: "cd2", x: "x1", y: "vc" }, CxnDef { ang: "cd4", x: "l", y: "b" }, CxnDef { ang: "cd4", x: "x2", y: "b" }, CxnDef { ang: "cd4", x: "r", y: "b" }, CxnDef { ang: "0", x: "x3", y: "vc" }],
            paths: &[],
        },
    ),
];

/// preset returns the definition of preset prst, if it is tabulated.
pub(crate) fn preset(prst: &str) -> Option<&'static PresetDef> {
    PRESET_TABLE.binary_search_by(|(n, _)| (*n).cmp(prst)).ok().map(|i| &PRESET_TABLE[i].1)
}
