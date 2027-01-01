//! One slide: its texts in the places of the layout, the picture, and the lines below the heads of columns. The table has a module of
//! its own.

use super::master::{Masters, name, slide_number};
use super::xml::{FIRST_SHAPE, GROUP, HEADER, Holder, NAMES, drawn, ink, place, safe, there};
use crate::layout::{Content, Layout, PICTURE, Place};
use crate::picture::Cut;
use crate::place::{Page, Words};
use crate::role::{Ink, Role};
use openctrl_core::editor::Area;

/// The picture of a slide, as the file holds it.
pub struct Shown {
    /// The link from the slide to it.
    pub link: String,
    pub about: String,
    pub cut: Cut,
}

impl Masters<'_> {
    /// `number` counts from 1.
    pub fn slide(&self, page: &Page, number: usize, picture: Option<&Shown>) -> String {
        let places = page.layout.places();
        let of = |content: Content| places.iter().find(|it| it.content == content);
        let (foot, texts): (Vec<&Words>, Vec<&Words>) =
            page.texts.iter().partition(|it| it.role == Role::Name);
        // In the order in which a screen reader goes through them. Each one gets the next number.
        let mut shapes: Vec<String> = Vec::new();
        let next = |shapes: &[String]| FIRST_SHAPE + shapes.len();
        for words in texts {
            shapes.push(self.words(next(&shapes), words, page.layout));
        }
        for line in &page.lines {
            shapes.push(self.line(next(&shapes), line));
        }
        if let Some((table, place)) = page.table.as_ref().zip(of(Content::Table)) {
            shapes.push(self.pen.table(next(&shapes), table, place));
        }
        if let Some((picture, place)) = picture.zip(of(Content::Picture)) {
            shapes.push(self.picture(next(&shapes), picture, place));
        }
        for words in foot {
            let text = self.pen.paragraphs(words);
            shapes.push(self.foot(next(&shapes), Role::Name, None, &text));
        }
        if page.layout.has_foot() {
            let text = slide_number(self.pen.writing.language(), &number.to_string());
            shapes.push(self.foot(next(&shapes), Role::SlideNumber, None, &text));
        }
        let shapes = shapes.concat();
        format!(
            r#"{HEADER}<p:sld {NAMES}><p:cSld><p:spTree>{GROUP}{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
        )
    }

    fn words(&self, id: usize, words: &Words, layout: Layout) -> String {
        let of_layout = layout.place(words.role, words.nth);
        let (kind, index, usual) =
            of_layout.map_or((None, None, None), |it| (it.kind, it.index, Some(it.area)));
        let is_as_usual = usual.is_some_and(|usual| there(&usual) == there(&words.area));
        Holder {
            id,
            name: name(Content::Text(words.role)),
            place: place(kind, index),
            shape: if is_as_usual {
                String::new()
            } else {
                there(&self.turned(words.area))
            },
            body: "<a:bodyPr/>".to_owned(),
            style: String::new(),
            paragraphs: self.pen.paragraphs(words),
        }
        .xml()
    }

    /// A line below the head of a column. It only looks nice, so a screen reader is told to pass over it.
    fn line(&self, id: usize, area: &Area) -> String {
        let (shape, ink) = (drawn(&self.turned(*area)), ink(Ink::Strong));
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Line {number}"><a:extLst><a:ext uri="{{C183D7F6-B498-43B3-948B-1728B52AA6E4}}"><adec:decorative xmlns:adec="http://schemas.microsoft.com/office/drawing/2017/decorative" val="1"/></a:ext></a:extLst></p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{shape}{ink}<a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#,
            number = id - 1
        )
    }

    fn picture(&self, id: usize, picture: &Shown, place: &Place) -> String {
        let Cut {
            at_the_sides,
            above_and_below,
        } = picture.cut;
        format!(
            r#"<p:pic><p:nvPicPr><p:cNvPr id="{id}" name="Picture {number}" descr="{about}"/><p:cNvPicPr><a:picLocks noGrp="1" noChangeAspect="1"/></p:cNvPicPr><p:nvPr><p:ph{place}/></p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed="{link}"/><a:srcRect l="{at_the_sides}" t="{above_and_below}" r="{at_the_sides}" b="{above_and_below}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{shape}</p:spPr></p:pic>"#,
            number = id - 1,
            about = safe(&picture.about).replace('\n', " "),
            place = self::place(place.kind, place.index),
            link = picture.link,
            shape = drawn(&self.turned(PICTURE)),
        )
    }
}
