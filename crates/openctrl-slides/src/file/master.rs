//! The master, the layouts and the page for notes: how a slide looks that somebody adds in the app, and where its places are.

use super::text::Pen;
use super::theme::COLOR_MAP;
use super::xml::{
    ENGLISH, FIRST_SHAPE, GROUP, HEADER, Holder, NAMES, body, drawn, place, safe, there,
};
use crate::layout::{self, Content, DATE, Layout, NAME, Place, SLIDE_NUMBER, area};
use crate::role::Role;
use openctrl_core::editor::Area;
use openctrl_core::slides::look;

/// All the fields for the number of a slide have this mark. The app needs one in this form and looks at nothing else in it.
const FIELD: &str = "{5E0C2F4B-9A37-4C1D-8B62-3D7A1F60C5E8}";
/// So deep can points stand below points.
const LEVELS: usize = 9;

/// Numbers that the master and its layouts share, so none comes twice. The format begins them here.
pub const MASTER_ID: u32 = 1 << 31;

/// Draws the parts that all slides have in common.
pub struct Masters<'a> {
    pub pen: &'a Pen<'a>,
    /// Of the presentation.
    pub name: &'a str,
}

/// The number of a slide, which the app keeps right when slides are moved.
pub fn slide_number(language: &str, now: &str) -> String {
    format!(
        r#"<a:p><a:fld id="{FIELD}" type="slidenum"><a:rPr lang="{language}" dirty="0"/><a:t>{now}</a:t></a:fld><a:endParaRPr lang="{language}" dirty="0"/></a:p>"#
    )
}

/// The words in a place that nobody has filled. They are never shown on a slide.
fn sample(words: &str) -> String {
    format!(r#"<a:p><a:r><a:rPr lang="{ENGLISH}"/><a:t>{words}</a:t></a:r></a:p>"#)
}

fn ground(color: &str) -> String {
    format!(
        r#"<p:bg><p:bgPr><a:solidFill><a:schemeClr val="{color}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>"#
    )
}

/// What a place is called in the list of the app, which a screen reader reads aloud.
pub fn name(content: Content) -> &'static str {
    match content {
        Content::Table => "Table",
        Content::Picture => "Picture",
        Content::Text(role) => match role {
            Role::FirstTitle | Role::Title => "Title",
            Role::FirstUnder | Role::Under => "Line below the title",
            Role::Points | Role::ColumnPoints => "Points",
            Role::ColumnHead => "Head",
            Role::Number => "Number",
            Role::Name => "Name of the presentation",
            Role::SlideNumber => "Slide number",
            Role::Text | Role::About | Role::TableHead | Role::Cell => "Text",
        },
    }
}

impl Masters<'_> {
    /// If the slides are read from the right, left and right are exchanged.
    pub fn turned(&self, area: Area) -> Area {
        let mut area = area;
        if self.pen.writing.is_from_the_right {
            area.x = look::SHEET.0 - area.right();
        }
        area
    }

    /// The links of a master go to its layouts first, in their order, and then to the theme.
    pub fn slide_master(&self) -> String {
        let levels =
            |role: Role| -> String { (1..=LEVELS).map(|it| self.pen.style(role, it)).collect() };
        let points = Layout::Points.places();
        let of = |content: Content| {
            let found = points.iter().find(|it| it.content == content);
            found.map(|it| it.area).unwrap_or_default()
        };
        let title = of(Content::Text(Role::Title));
        let words = Area {
            x: look::EDGE,
            width: layout::WIDTH,
            ..of(Content::Text(Role::Points))
        };
        let holder = |id, role, kind, index, area, paragraphs| {
            let shape = drawn(&self.turned(area));
            let (body, name) = (body(role), name(Content::Text(role)));
            let place = place(Some(kind), index);
            // The title and the points look as the styles at the end say, which all layouts inherit.
            let style = match role {
                Role::Title | Role::Points => String::new(),
                role => self.pen.style(role, 1),
            };
            Holder {
                id,
                name,
                place,
                shape,
                body,
                style,
                paragraphs,
            }
            .xml()
        };
        let [name, number] = Layout::Points.foot();
        let date = area(name.right() - 100.0, name.y, 100.0, name.height);
        let name = area(name.x, name.y, name.width - 110.0, name.height);
        let nothing = format!(r#"<a:p><a:endParaRPr lang="{ENGLISH}"/></a:p>"#);
        let shapes = [
            holder(2, Role::Title, "title", None, title, sample("Title")),
            holder(3, Role::Points, "body", Some(1), words, sample("Text")),
            holder(
                4,
                Role::Name,
                "ftr",
                Some(NAME),
                name,
                self.name_of_presentation(),
            ),
            holder(5, Role::SlideNumber, "dt", Some(DATE), date, nothing),
            holder(
                6,
                Role::SlideNumber,
                "sldNum",
                Some(SLIDE_NUMBER),
                number,
                slide_number(ENGLISH, "‹#›"),
            ),
        ]
        .concat();
        let layouts: String = Layout::ALL
            .iter()
            .map(|it| {
                let (id, link) = (MASTER_ID as usize + it.number(), it.number());
                format!(r#"<p:sldLayoutId id="{id}" r:id="rId{link}"/>"#)
            })
            .collect();
        format!(
            r#"{HEADER}<p:sldMaster {NAMES}><p:cSld>{ground}<p:spTree>{GROUP}{shapes}</p:spTree></p:cSld>{COLOR_MAP}<p:sldLayoutIdLst>{layouts}</p:sldLayoutIdLst><p:txStyles><p:titleStyle>{title}</p:titleStyle><p:bodyStyle>{points}</p:bodyStyle><p:otherStyle>{other}</p:otherStyle></p:txStyles></p:sldMaster>"#,
            ground = ground("bg1"),
            title = self.pen.style(Role::Title, 1),
            points = levels(Role::Points),
            other = self.text_styles(),
        )
    }

    /// Of a text box that somebody adds, and of everything that has no place in a layout.
    pub fn text_styles(&self) -> String {
        let styles: String = (1..=LEVELS)
            .map(|it| self.pen.style(Role::About, it))
            .collect();
        format!(r#"<a:defPPr><a:defRPr lang="{ENGLISH}"/></a:defPPr>{styles}"#)
    }

    pub fn layout(&self, layout: Layout) -> String {
        let mut shapes = String::new();
        let places = layout.places();
        for (id, place) in (FIRST_SHAPE..).zip(&places) {
            shapes += &self.empty(id, place);
        }
        if layout.has_foot() {
            let [name, number] = layout.foot();
            let id = FIRST_SHAPE + places.len();
            let [name_text, number_text] =
                [self.name_of_presentation(), slide_number(ENGLISH, "‹#›")];
            shapes += &self.foot(id, Role::Name, Some(name), &name_text);
            shapes += &self.foot(id + 1, Role::SlideNumber, Some(number), &number_text);
        }
        let ground = if layout == Layout::First {
            ground("accent1")
        } else {
            String::new()
        };
        // One that the format does not know says that a person has made it.
        let kind = match layout.kind() {
            Some(kind) => format!(r#"type="{kind}""#),
            None => r#"userDrawn="1""#.to_owned(),
        };
        format!(
            r#"{HEADER}<p:sldLayout {NAMES} {kind} preserve="1"><p:cSld name="{name}">{ground}<p:spTree>{GROUP}{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#,
            name = layout.name(),
        )
    }

    fn empty(&self, id: usize, place: &Place) -> String {
        let (role, words) = match place.content {
            Content::Text(role @ (Role::FirstTitle | Role::Title)) => (role, "Title"),
            Content::Text(role) => (role, "Text"),
            Content::Table => (Role::Cell, "Table"),
            Content::Picture => (Role::About, "Picture"),
        };
        Holder {
            id,
            name: name(place.content),
            place: self::place(place.kind, place.index),
            shape: there(&self.turned(place.area)),
            body: body(role),
            style: self.pen.style(role, 1),
            paragraphs: sample(words),
        }
        .xml()
    }

    /// One of the two texts at the bottom. `area` is nothing where the layout says it.
    pub fn foot(&self, id: usize, role: Role, area: Option<Area>, paragraphs: &str) -> String {
        let (kind, index) = match role {
            Role::SlideNumber => ("sldNum", SLIDE_NUMBER),
            _ => ("ftr", NAME),
        };
        let is_in_layout = area.is_some();
        Holder {
            id,
            name: name(Content::Text(role)),
            place: place(Some(kind), Some(index)),
            shape: area.map(|it| there(&self.turned(it))).unwrap_or_default(),
            body: if is_in_layout {
                body(role)
            } else {
                "<a:bodyPr/>".to_owned()
            },
            style: if is_in_layout {
                self.pen.style(role, 1)
            } else {
                String::new()
            },
            paragraphs: paragraphs.to_owned(),
        }
        .xml()
    }

    fn name_of_presentation(&self) -> String {
        sample(&safe(self.name))
    }

    /// The page for the notes: the slide above, and the text below it. It is printed, so it is black on white in every look.
    pub fn notes_master(&self) -> String {
        // Upright, 7.5 by 10 inches, in the same unit as the sheet.
        let slide = area(36.0, 36.0, 288.0, 162.0);
        let words = area(36.0, 216.0, 288.0, 222.0);
        let style: String = (1..=LEVELS)
            .map(|level| self.pen.style_of_notes(level))
            .collect();
        let text = Holder {
            id: 3,
            name: "Notes",
            place: r#" type="body" sz="quarter" idx="3""#.to_owned(),
            shape: drawn(&words),
            body: r#"<a:bodyPr vert="horz" lIns="0" tIns="0" rIns="0" bIns="0" rtlCol="0"/>"#
                .to_owned(),
            style: String::new(),
            paragraphs: sample("Notes"),
        };
        format!(
            r#"{HEADER}<p:notesMaster {NAMES}><p:cSld>{ground}<p:spTree>{GROUP}{image}{text}</p:spTree></p:cSld>{COLOR_MAP}<p:notesStyle>{style}</p:notesStyle></p:notesMaster>"#,
            ground = ground("bg1"),
            image = image_of_slide(
                r#" type="sldImg" idx="2""#,
                &format!(
                    r#"<p:spPr>{}<a:noFill/><a:ln w="12700"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill></a:ln></p:spPr>"#,
                    drawn(&slide)
                )
            ),
            text = text.xml(),
        )
    }

    /// The notes of one slide. The links go to the notes master and to the slide.
    pub fn notes(&self, text: &str) -> String {
        let text = Holder {
            id: 3,
            name: "Notes",
            place: r#" type="body" idx="1""#.to_owned(),
            shape: String::new(),
            body: "<a:bodyPr/>".to_owned(),
            style: String::new(),
            paragraphs: self.pen.notes(text),
        };
        format!(
            r#"{HEADER}<p:notes {NAMES}><p:cSld><p:spTree>{GROUP}{image}{text}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>"#,
            image = image_of_slide(r#" type="sldImg""#, "<p:spPr/>"),
            text = text.xml(),
        )
    }
}

/// The small picture of the slide on the page with its notes.
fn image_of_slide(place: &str, shape: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Slide 1"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph{place}/></p:nvPr></p:nvSpPr>{shape}</p:sp>"#
    )
}
