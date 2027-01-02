//! A table that can be changed in the app, with lines between its rows and none between its columns.

use super::text::Pen;
use super::xml::{emu, frame, place};
use crate::layout::Place;
use crate::place::{Table, roles};
use openctrl_core::slides::look;

/// Of a cell, on one side.
enum Line {
    Nothing,
    /// Below the head, in the strong color.
    Head,
    Row,
}

impl Line {
    fn xml(&self, side: &str) -> String {
        let (width, color) = match self {
            Line::Nothing => return format!(r#"<a:{side} w="12700"><a:noFill/></a:{side}>"#),
            Line::Head => (look::HEAD_LINE, "accent1"),
            Line::Row => (look::ROW_LINE, "bg2"),
        };
        format!(
            r#"<a:{side} w="{}" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:schemeClr val="{color}"/></a:solidFill><a:prstDash val="solid"/></a:{side}>"#,
            emu(width)
        )
    }
}

impl Pen<'_> {
    pub fn table(&self, id: usize, table: &Table, place: &Place) -> String {
        let from_the_right = self.writing.is_from_the_right;
        // The format also has a mark for a table that is read from the right. But with it, the app of a Mac puts the table outside the
        // slide. So the columns are written as they are seen, which looks the same in every app.
        let as_seen = |columns: &mut dyn Iterator<Item = String>| {
            let mut columns: Vec<String> = columns.collect();
            if from_the_right {
                columns.reverse();
            }
            columns.concat()
        };
        let widths = table.widths.iter();
        let columns =
            as_seen(&mut widths.map(|width| format!(r#"<a:gridCol w="{}"/>"#, emu(*width))));
        let mut above = Line::Nothing;
        let mut rows = String::new();
        for (nth, (row, role)) in table.rows.iter().zip(roles()).enumerate() {
            let below = if nth == 0 { Line::Head } else { Line::Row };
            // The line below a row is also the one above the next. Both say the same, or each app would take another one of them.
            let (none, nothing) = (Line::Nothing.xml("lnL"), Line::Nothing.xml("lnR"));
            let lines = [none, nothing, above.xml("lnT"), below.xml("lnB")].concat();
            let (left, right) = if from_the_right {
                ("marR", "marL")
            } else {
                ("marL", "marR")
            };
            // The app of a Mac leaves out the room above and below the text, and keeps only the height of the row. At the top, the text
            // would stick to the line above it there.
            let properties = format!(
                r#"<a:tcPr {left}="0" {right}="{beside}" marT="{around}" marB="{around}" anchor="ctr">{lines}<a:noFill/></a:tcPr>"#,
                beside = emu(look::BESIDE_CELL),
                around = emu(table.around),
            );
            let mut cells = row.cells.iter().map(|text| {
                let text = self.cell(text, role, table);
                format!(
                    "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{text}</a:txBody>{properties}</a:tc>"
                )
            });
            let (height, cells) = (emu(row.height), as_seen(&mut cells));
            rows += &format!(r#"<a:tr h="{height}">{cells}</a:tr>"#);
            above = below;
        }
        format!(
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="Table {number}"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr><p:ph{place}/></p:nvPr></p:nvGraphicFramePr>{frame}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr firstRow="1"/><a:tblGrid>{columns}</a:tblGrid>{rows}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#,
            number = id - 1,
            place = self::place(place.kind, place.index),
            frame = frame("p:xfrm", &table.area),
        )
    }
}
