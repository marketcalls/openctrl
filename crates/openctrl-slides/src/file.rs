//! Writes the pages into a file of the kind `.pptx`. The published description of the format allows more than the apps accept, so this
//! keeps to the structure that the app itself writes: one master with its layouts, two themes, and a page for notes.

mod master;
mod package;
mod slide;
mod table;
mod text;
mod theme;
mod xml;
pub mod zip;

use crate::clean;
use crate::layout::{Layout, PICTURE};
use crate::picture::{PictureFile, Shape};
use crate::place::Page;
use crate::writing::Writing;
use master::{MASTER_ID, Masters};
use openctrl_core::slides::{Look, Picture, look};
use package::{Kind, Package};
use slide::Shown;
use std::collections::HashMap;
use text::Pen;
use xml::{HEADER, NAMES, emu, safe};

pub use zip::TooLarge;

const PRESENTATION: &str = "ppt/presentation.xml";
const MASTER: &str = "ppt/slideMasters/slideMaster1.xml";
const NOTES_MASTER: &str = "ppt/notesMasters/notesMaster1.xml";
const THEME: &str = "ppt/theme/theme1.xml";
const NOTES_THEME: &str = "ppt/theme/theme2.xml";
/// The format counts the slides from here.
const FIRST_SLIDE: usize = 256;

/// Everything that goes into the file.
pub struct ToWrite<'a> {
    pub name: &'a str,
    pub look: Look,
    pub pages: &'a [Page],
    /// By the names under which the slides call them. Each of them is a picture that [`Shape`] knows.
    pub pictures: &'a HashMap<String, (PictureFile, Shape)>,
    pub writing: &'a Writing,
}

/// A picture that is in the file already.
struct Stored<'a> {
    path: String,
    file: &'a PictureFile,
    shape: Shape,
}

pub fn write(content: &ToWrite) -> Result<Vec<u8>, TooLarge> {
    let pen = Pen {
        writing: content.writing,
    };
    let masters = Masters {
        pen: &pen,
        name: content.name,
    };
    let mut package = Package::default();
    about(&mut package, content);
    write_masters(&mut package, &masters, content.look);
    let pictures = store_pictures(&mut package, content);
    let mut slides = Vec::new();
    for (number, page) in (1..).zip(content.pages) {
        slides.push(write_slide(&mut package, &masters, &pictures, page, number));
    }
    presentation(&mut package, &masters, &slides);
    package.finish()
}

/// What the system shows about the file. Nobody's name stands there, and no time, which would make every file another one.
fn about(package: &mut Package, content: &ToWrite) {
    let core = format!(
        r#"{HEADER}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title></cp:coreProperties>"#,
        safe(content.name)
    );
    let notes = content.pages.iter().filter(|it| !it.slide.notes.is_empty());
    let app = format!(
        r#"{HEADER}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>openctrl</Application><Slides>{}</Slides><Notes>{}</Notes></Properties>"#,
        content.pages.len(),
        notes.count()
    );
    package.link("", Kind::Presentation, PRESENTATION);
    for (name, kind, xml) in [
        ("docProps/core.xml", Kind::About, core),
        ("docProps/app.xml", Kind::AboutApp, app),
    ] {
        package.add(name, kind, xml);
        package.link("", kind, name);
    }
}

/// The notes have a theme of their own, in the colors for paper. An app calls a file damaged where two masters share one.
fn write_masters(package: &mut Package, masters: &Masters, look: Look) {
    for layout in Layout::ALL {
        let name = path_of(layout);
        package.add(&name, Kind::SlideLayout, masters.layout(layout));
        package.link(MASTER, Kind::SlideLayout, &name);
        package.link(&name, Kind::SlideMaster, MASTER);
    }
    for (master, kind, xml, path, look) in [
        (
            MASTER,
            Kind::SlideMaster,
            masters.slide_master(),
            THEME,
            look,
        ),
        (
            NOTES_MASTER,
            Kind::NotesMaster,
            masters.notes_master(),
            NOTES_THEME,
            Look::Day,
        ),
    ] {
        package.add(master, kind, xml);
        package.add(path, Kind::Theme, theme::theme(look, masters.pen.writing));
        package.link(master, Kind::Theme, path);
    }
}

fn path_of(layout: Layout) -> String {
    format!("ppt/slideLayouts/slideLayout{}.xml", layout.number())
}

/// Each picture is there once, also if several slides show it.
fn store_pictures<'a>(package: &mut Package, content: &'a ToWrite) -> HashMap<&'a str, Stored<'a>> {
    let mut stored = HashMap::new();
    let pictures = content.pages.iter().map(|page| &page.slide.picture);
    for name in pictures.filter_map(name_of_picture) {
        let Some((file, shape)) = content.pictures.get(name) else {
            continue;
        };
        if stored.contains_key(name) {
            continue;
        }
        let ending = shape.kind.ending();
        let path = format!("ppt/media/image{}.{ending}", stored.len() + 1);
        package.add(&path, Kind::Picture(shape.kind), &*file.bytes);
        let shape = *shape;
        stored.insert(name, Stored { path, file, shape });
    }
    stored
}

fn name_of_picture(picture: &Option<Picture>) -> Option<&str> {
    match picture {
        Some(Picture::Kept(name)) => Some(name),
        _ => None,
    }
}

/// Gives the path of the slide.
fn write_slide(
    package: &mut Package,
    masters: &Masters,
    pictures: &HashMap<&str, Stored>,
    page: &Page,
    number: usize,
) -> String {
    let path = format!("ppt/slides/slide{number}.xml");
    package.link(&path, Kind::SlideLayout, &path_of(page.layout));
    let stored = name_of_picture(&page.slide.picture).and_then(|name| pictures.get(name));
    let picture = stored.map(|stored| {
        let about = clean::text(&stored.file.about);
        let about = [&*about, &page.slide.title, masters.name, "Picture"];
        Shown {
            link: package.link(&path, Kind::Picture(stored.shape.kind), &stored.path),
            cut: stored.shape.cut_for(&PICTURE),
            about: about
                .into_iter()
                .find(|it| !it.is_empty())
                .unwrap_or_default()
                .to_owned(),
        }
    });
    package.add(
        &path,
        Kind::Slide,
        masters.slide(page, number, picture.as_ref()),
    );
    if !page.slide.notes.is_empty() {
        let notes = format!("ppt/notesSlides/notesSlide{number}.xml");
        package.link(&path, Kind::NotesSlide, &notes);
        package.link(&notes, Kind::NotesMaster, NOTES_MASTER);
        package.link(&notes, Kind::Slide, &path);
        package.add(&notes, Kind::NotesSlide, masters.notes(&page.slide.notes));
    }
    path
}

/// The part that leads to all others.
fn presentation(package: &mut Package, masters: &Masters, slides: &[String]) {
    let master = package.link(PRESENTATION, Kind::SlideMaster, MASTER);
    let list = (FIRST_SLIDE..).zip(slides).map(|(id, path)| {
        let link = package.link(PRESENTATION, Kind::Slide, path);
        format!(r#"<p:sldId id="{id}" r:id="{link}"/>"#)
    });
    let list: String = list.collect();
    let list = if list.is_empty() {
        list
    } else {
        format!("<p:sldIdLst>{list}</p:sldIdLst>")
    };
    let notes = package.link(PRESENTATION, Kind::NotesMaster, NOTES_MASTER);
    add_settings(package);
    package.link(PRESENTATION, Kind::Theme, THEME);
    let from_the_right = if masters.pen.writing.is_from_the_right {
        r#" rtl="1""#
    } else {
        ""
    };
    let xml = format!(
        r#"{HEADER}<p:presentation {NAMES}{from_the_right} saveSubsetFonts="1"><p:sldMasterIdLst><p:sldMasterId id="{MASTER_ID}" r:id="{master}"/></p:sldMasterIdLst><p:notesMasterIdLst><p:notesMasterId r:id="{notes}"/></p:notesMasterIdLst>{list}<p:sldSz cx="{width}" cy="{height}"/><p:notesSz cx="6858000" cy="9144000"/><p:defaultTextStyle>{styles}</p:defaultTextStyle></p:presentation>"#,
        width = emu(look::SHEET.0),
        height = emu(look::SHEET.1),
        styles = masters.text_styles(),
    );
    package.add(PRESENTATION, Kind::Presentation, xml);
}

/// How the app shows the presentation, and how it draws a table that somebody adds. They say nothing special, but the app itself
/// never leaves them out.
fn add_settings(package: &mut Package) {
    const SCALE: &str = r#"<p:cViewPr><p:scale><a:sx n="1" d="1"/><a:sy n="1" d="1"/></p:scale><p:origin x="0" y="0"/></p:cViewPr>"#;
    // The name of a style that the app knows by itself.
    const USUAL_TABLE: &str = "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}";
    let view = format!(
        r#"{HEADER}<p:viewPr {NAMES}><p:normalViewPr><p:restoredLeft sz="15620"/><p:restoredTop sz="80000"/></p:normalViewPr><p:slideViewPr><p:cSldViewPr>{SCALE}<p:guideLst/></p:cSldViewPr></p:slideViewPr><p:notesTextViewPr>{SCALE}</p:notesTextViewPr><p:gridSpacing cx="76200" cy="76200"/></p:viewPr>"#
    );
    let tables = format!(
        r#"{HEADER}<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" def="{USUAL_TABLE}"/>"#
    );
    let show = format!("{HEADER}<p:presentationPr {NAMES}/>");
    for (name, kind, xml) in [
        ("ppt/presProps.xml", Kind::PresentationSettings, show),
        ("ppt/viewProps.xml", Kind::ViewSettings, view),
        ("ppt/tableStyles.xml", Kind::TableStyles, tables),
    ] {
        package.add(name, kind, xml);
        package.link(PRESENTATION, kind, name);
    }
}
