//! What the app shows of a finished file. A text that says nothing about its size or its color gets it from its place in the layout,
//! then from the master, and the colors and fonts at the end from the theme. This goes the same way, with nothing of what wrote it.

use super::check::Deck;
use super::reader::Node;
use crate::script::{Script, Slot};
use openctrl_core::editor::Area;
use openctrl_core::slides::look::{EMU, POINTS};

/// One slide with everything from which it gets its look, the nearest first.
pub struct Shown<'d> {
    pub slide: &'d Node,
    layout: &'d Node,
    pub master: &'d Node,
    pub theme: &'d Node,
}

/// A text in its box. All lengths are those of the sheet of the look.
#[derive(Debug)]
pub struct Text {
    /// Where the box is. A cell of a table has none of its own.
    pub area: Option<Area>,
    /// Where the text stands in its box: `t`, `ctr` or `b`.
    pub anchor: String,
    pub wraps: bool,
    pub paragraphs: Vec<Paragraph>,
}

#[derive(Debug)]
pub struct Paragraph {
    /// As a share of what its font has by itself.
    pub line: f32,
    pub between: f32,
    /// `l` or `r`
    pub side: String,
    pub is_from_the_right: bool,
    /// How far the first line and the others begin inside the box.
    pub begins: [f32; 2],
    /// The sign before it, with its color.
    pub dash: Option<(String, u32)>,
    pub runs: Vec<Run>,
}

#[derive(Debug)]
pub struct Run {
    pub text: String,
    pub size: f32,
    /// Between two letters.
    pub spacing: f32,
    pub is_bold: bool,
    pub color: u32,
    pub font: String,
}

impl Paragraph {
    pub fn plain(&self) -> String {
        self.runs.iter().map(|it| &*it.text).collect()
    }
}

impl Text {
    pub fn plain(&self) -> String {
        self.paragraphs.iter().map(Paragraph::plain).collect()
    }
}

/// How wide a line is, and its color.
pub type Line = Option<(f32, u32)>;

pub struct Cell {
    pub text: Text,
    /// Left, right, top and bottom.
    pub around: [f32; 4],
    pub lines: [Line; 4],
    pub is_filled: bool,
}

pub struct Table {
    pub area: Area,
    pub is_from_the_right: bool,
    pub widths: Vec<f32>,
    pub heights: Vec<f32>,
    pub rows: Vec<Vec<Cell>>,
}

/// From the unit of the file.
fn length(node: &Node, attribute: &str) -> f32 {
    let emu: i64 = node.get(attribute).unwrap_or("0").parse().unwrap();
    (emu as f64 / EMU as f64) as f32
}

/// From hundredths of a point.
fn of_points(points: &str) -> f32 {
    points.parse::<f32>().unwrap() / 100.0 / POINTS
}

pub fn area(frame: &Node) -> Area {
    let [from, size] = ["a:off", "a:ext"].map(|name| frame.child(name).unwrap());
    Area {
        x: length(from, "x"),
        y: length(from, "y"),
        width: length(size, "cx"),
        height: length(size, "cy"),
    }
}

fn holder(shape: &Node) -> Option<&Node> {
    shape.named("p:ph").first().copied()
}

/// The master has one place for each of these, whatever a layout calls it.
fn kind_in_master(holder: &Node) -> &str {
    match holder.get("type") {
        Some("title" | "ctrTitle") => "title",
        Some(foot @ ("ftr" | "sldNum" | "dt")) => foot,
        _ => "body",
    }
}

impl<'d> Shown<'d> {
    /// `slide` is the name of the part.
    pub fn of(deck: &'d Deck, slide: &str) -> Shown<'d> {
        let next = |from: &str, kind| deck.linked(from, kind)[0].to_owned();
        let layout = next(slide, "slideLayout");
        let master = next(&layout, "slideMaster");
        let theme = next(&master, "theme");
        Shown {
            slide: &deck.nodes[slide],
            layout: &deck.nodes[&layout],
            master: &deck.nodes[&master],
            theme: &deck.nodes[&theme],
        }
    }

    /// The color of the whole slide.
    pub fn ground(&self) -> u32 {
        let own = [self.slide, self.layout, self.master];
        let ground = own
            .iter()
            .find_map(|it| it.at(&["p:cSld", "p:bg", "p:bgPr"]));
        self.color(ground.unwrap()).unwrap()
    }

    /// The same place on the slide, in the layout and in the master.
    fn same_places(&self, shape: &'d Node) -> Vec<&'d Node> {
        let wanted = holder(shape).unwrap();
        let find = |part: &'d Node, fits: &dyn Fn(&Node) -> bool| -> &'d Node {
            let shapes = part.named("p:sp").into_iter();
            let mut shapes = shapes.filter(|it| holder(it).is_some_and(fits));
            shapes.next().unwrap()
        };
        let in_layout = find(self.layout, &|it| match wanted.get("idx") {
            Some(index) => it.get("idx") == Some(index),
            None => kind_in_master(it) == "title",
        });
        let kind = kind_in_master(holder(in_layout).unwrap());
        let in_master = find(self.master, &|it| kind_in_master(it) == kind);
        vec![shape, in_layout, in_master]
    }

    /// The texts of the slide in their places, without those in a table, in the order of the file.
    pub fn texts(&self) -> Vec<Text> {
        let shapes = self.slide.named("p:sp").into_iter();
        let shapes = shapes.filter(|it| holder(it).is_some());
        shapes.map(|shape| self.text(shape)).collect()
    }

    fn text(&self, shape: &'d Node) -> Text {
        let places = self.same_places(shape);
        let frames = places.iter().filter_map(|it| it.at(&["p:spPr", "a:xfrm"]));
        let bodies = places
            .iter()
            .filter_map(|it| it.at(&["p:txBody", "a:bodyPr"]));
        let bodies: Vec<&Node> = bodies.collect();
        let of_body = |name| bodies.iter().find_map(|it| it.get(name));
        let level = ["p:txBody", "a:lstStyle", "a:lvl1pPr"];
        let mut styles: Vec<&Node> = places.iter().filter_map(|it| it.at(&level)).collect();
        let of_master = match kind_in_master(holder(shape).unwrap()) {
            "title" => "p:titleStyle",
            "body" => "p:bodyStyle",
            _ => "p:otherStyle",
        };
        styles.extend(self.master.at(&["p:txStyles", of_master, "a:lvl1pPr"]));
        // The app keeps a little room inside of a box if nobody says that there is none.
        for side in ["lIns", "tIns", "rIns", "bIns"] {
            assert_eq!(of_body(side), Some("0"));
        }
        Text {
            area: frames.map(area).next(),
            anchor: of_body("anchor").unwrap_or("t").to_owned(),
            wraps: of_body("wrap") != Some("none"),
            paragraphs: self.paragraphs(shape.child("p:txBody").unwrap(), &styles),
        }
    }

    fn paragraphs(&self, body: &Node, styles: &[&Node]) -> Vec<Paragraph> {
        let paragraphs = body.children.iter().filter(|it| it.name == "a:p");
        let paragraph = |node: &Node| {
            let own = node.child("a:pPr").into_iter();
            let about: Vec<&Node> = own.chain(styles.iter().copied()).collect();
            let of = |name| about.iter().find_map(|it| it.get(name));
            let inside = |way: &[&str]| -> Option<String> {
                let found = about.iter().find_map(|it| it.at(way))?;
                Some(found.get("val")?.to_owned())
            };
            let emu = |name| of(name).unwrap_or("0").parse::<f32>().unwrap() / EMU as f32;
            let line = inside(&["a:lnSpc", "a:spcPct"]).unwrap_or("100000".into());
            let between = inside(&["a:spcBef", "a:spcPts"]).unwrap_or("0".into());
            let marks = about.iter().flat_map(|it| &it.children);
            let mut marks = marks.filter(|it| matches!(&*it.name, "a:buNone" | "a:buChar"));
            let dash = marks.next().filter(|it| it.name == "a:buChar").map(|it| {
                let color = about.iter().find_map(|it| it.child("a:buClr"));
                let sign = it.get("char").unwrap().to_owned();
                (sign, self.scheme(color.unwrap()).unwrap())
            });
            Paragraph {
                line: line.parse::<f32>().unwrap() / 100_000.0,
                between: of_points(&between),
                side: of("algn").unwrap_or("l").to_owned(),
                is_from_the_right: of("rtl") == Some("1"),
                begins: [emu("marL") + emu("indent"), emu("marL")],
                dash,
                runs: self.runs(node, styles),
            }
        };
        paragraphs.map(paragraph).collect()
    }

    fn runs(&self, paragraph: &Node, styles: &[&Node]) -> Vec<Run> {
        let runs = paragraph.children.iter();
        let runs = runs.filter(|it| matches!(&*it.name, "a:r" | "a:br" | "a:fld"));
        let run = |node: &Node| {
            let usual = styles.iter().filter_map(|it| it.child("a:defRPr"));
            let about: Vec<&Node> = node.child("a:rPr").into_iter().chain(usual).collect();
            let of = |name| about.iter().find_map(|it| it.get(name));
            let text = match node.child("a:t") {
                Some(text) => text.text.clone(),
                None => "\n".to_owned(),
            };
            Run {
                size: of_points(of("sz").unwrap_or("1800")),
                spacing: of_points(of("spc").unwrap_or("0")),
                is_bold: of("b") == Some("1"),
                color: about.iter().find_map(|it| self.color(it)).unwrap_or(0),
                font: self.font(&text, &about),
                text,
            }
        };
        runs.map(run).collect()
    }

    /// The one that the app takes for these letters.
    fn font(&self, text: &str, about: &[&Node]) -> String {
        let script = text.chars().find_map(Script::of);
        let (tag, short) = match script.map_or(Slot::Latin, |it| it.slot) {
            Slot::Latin => ("a:latin", "lt"),
            Slot::EastAsian => ("a:ea", "ea"),
            Slot::Complex => ("a:cs", "cs"),
        };
        let font = about.iter().find_map(|it| it.child(tag)?.get("typeface"));
        let of_theme = match font {
            Some(font) if font == format!("+mj-{short}") => "a:majorFont",
            None => "a:minorFont",
            Some(font) if font == format!("+mn-{short}") => "a:minorFont",
            Some(font) => return font.to_owned(),
        };
        let found = self.theme.named(of_theme)[0].child(tag).unwrap();
        found.get("typeface").unwrap().to_owned()
    }

    /// Of something that is filled with one color.
    fn color(&self, node: &Node) -> Option<u32> {
        self.scheme(node.child("a:solidFill")?)
    }

    fn scheme(&self, node: &Node) -> Option<u32> {
        let name = node.child("a:schemeClr")?.get("val")?;
        let name = self.master.child("p:clrMap")?.get(name).unwrap_or(name);
        let found = self.theme.named("a:clrScheme")[0].child(&format!("a:{name}"))?;
        u32::from_str_radix(found.child("a:srgbClr")?.get("val")?, 16).ok()
    }

    /// The lines that stand outside of all places, with their colors.
    pub fn lines(&self) -> Vec<(Area, u32)> {
        let shapes = self.slide.named("p:sp").into_iter();
        let shapes = shapes.filter(|it| holder(it).is_none());
        let line = |shape: &Node| {
            let about = shape.child("p:spPr").unwrap();
            (
                area(about.child("a:xfrm").unwrap()),
                self.color(about).unwrap(),
            )
        };
        shapes.map(line).collect()
    }

    pub fn table(&self) -> Option<Table> {
        let frame = *self.slide.named("p:graphicFrame").first()?;
        let table = frame.named("a:tbl")[0];
        let rows = table.named("a:tr");
        let cells = |row: &Node| row.named("a:tc").iter().map(|it| self.cell(it)).collect();
        Some(Table {
            area: area(frame.child("p:xfrm")?),
            is_from_the_right: table.child("a:tblPr")?.get("rtl") == Some("1"),
            widths: table
                .named("a:gridCol")
                .iter()
                .map(|it| length(it, "w"))
                .collect(),
            heights: rows.iter().map(|it| length(it, "h")).collect(),
            rows: rows.iter().map(|it| cells(it)).collect(),
        })
    }

    fn cell(&self, cell: &Node) -> Cell {
        let about = cell.child("a:tcPr").unwrap();
        let line = |side| {
            let line = about.child(side)?;
            Some((length(line, "w"), self.color(line)?))
        };
        Cell {
            text: Text {
                area: None,
                anchor: about.get("anchor").unwrap_or("t").to_owned(),
                wraps: true,
                paragraphs: self.paragraphs(cell.child("a:txBody").unwrap(), &[]),
            },
            around: ["marL", "marR", "marT", "marB"].map(|side| length(about, side)),
            lines: ["a:lnL", "a:lnR", "a:lnT", "a:lnB"].map(line),
            is_filled: about.child("a:noFill").is_none(),
        }
    }
}
