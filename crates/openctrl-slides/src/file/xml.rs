//! Small pieces that every part of the file needs.

use crate::layout::{DATE, SLIDE_NUMBER};
use crate::role::{Anchor, Ink, Role};
use openctrl_core::editor::Area;
use openctrl_core::slides::look;

pub const HEADER: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// The names of the three parts of the format that a slide uses.
pub const NAMES: &str = concat!(
    r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
    r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#,
);

/// Every drawing begins with a group that holds the rest. It has the number 1, so the first shape gets [`FIRST_SHAPE`].
pub const GROUP: &str = concat!(
    r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm>"#,
    r#"<a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#,
);
pub const FIRST_SHAPE: usize = 2;

/// The language of our own words in the file.
pub const ENGLISH: &str = "en-US";

/// Also for a value between quotes. What the format cannot hold has gone before.
pub fn safe(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            letter => safe.push(letter),
        }
    }
    safe
}

/// From the sheet of the look into the unit of the file.
pub fn emu(length: f32) -> i64 {
    (f64::from(length) * look::EMU as f64).round() as i64
}

/// Letters are counted in hundredths of a point.
pub fn points(length: f32) -> i64 {
    (f64::from(length * look::POINTS) * 100.0).round() as i64
}

/// Where something is. `tag` is `a:xfrm` or `p:xfrm`.
pub fn frame(tag: &str, area: &Area) -> String {
    format!(
        r#"<{tag}><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></{tag}>"#,
        emu(area.x),
        emu(area.y),
        emu(area.width),
        emu(area.height)
    )
}

/// At another place than in the layout.
pub fn there(area: &Area) -> String {
    frame("a:xfrm", area)
}

/// The master also says that it is a rectangle, and everything else gets it from there.
pub fn drawn(area: &Area) -> String {
    format!(
        r#"{}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#,
        there(area)
    )
}

/// A place of a layout, or what fills it on a slide.
pub struct Holder<'a> {
    pub id: usize,
    pub name: &'a str,
    /// What stands in the tag that makes it a place.
    pub place: String,
    /// Where it is, see [`there`] and [`drawn`]. Nothing if it is where the layout has it.
    pub shape: String,
    /// The whole tag.
    pub body: String,
    /// How its texts look where they do not say so themselves.
    pub style: String,
    pub paragraphs: String,
}

impl Holder<'_> {
    pub fn xml(&self) -> String {
        let Holder {
            id,
            name,
            place,
            shape,
            body,
            style,
            paragraphs,
        } = self;
        let shape = if shape.is_empty() {
            "<p:spPr/>".to_owned()
        } else {
            format!("<p:spPr>{shape}</p:spPr>")
        };
        let style = if style.is_empty() {
            "<a:lstStyle/>".to_owned()
        } else {
            format!("<a:lstStyle>{style}</a:lstStyle>")
        };
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name} {number}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph{place}/></p:nvPr></p:nvSpPr>{shape}<p:txBody>{body}{style}{paragraphs}</p:txBody></p:sp>"#,
            number = id - 1
        )
    }
}

/// The attributes that make a shape a place. Those at the bottom are marked as small ones, as the app does it.
pub fn place(kind: Option<&str>, index: Option<u32>) -> String {
    let kind = kind.map(|kind| format!(r#" type="{kind}""#));
    let small = matches!(index, Some(DATE..=SLIDE_NUMBER)).then(|| r#" sz="quarter""#.to_owned());
    let index = index.map(|index| format!(r#" idx="{index}""#));
    [kind, small, index].into_iter().flatten().collect()
}

/// What the box of a text does with it. In the layouts, so that every slide gets it from there.
pub fn body(role: Role) -> String {
    let anchor = match role.anchor() {
        Anchor::Top => "t",
        Anchor::Middle => "ctr",
        Anchor::Bottom => "b",
    };
    // A number has one line. In another font it may be a little wider, but must not break.
    let (wrap, fitting) = match role {
        Role::Number => ("none", "<a:noAutofit/>"),
        _ => ("square", "<a:normAutofit/>"),
    };
    format!(
        r#"<a:bodyPr vert="horz" wrap="{wrap}" lIns="0" tIns="0" rIns="0" bIns="0" rtlCol="0" anchor="{anchor}">{fitting}</a:bodyPr>"#
    )
}

/// A color of the theme. They change together when somebody takes another set of colors in the app.
pub fn ink(ink: Ink) -> &'static str {
    match ink {
        Ink::Text => r#"<a:solidFill><a:schemeClr val="tx1"/></a:solidFill>"#,
        Ink::Quiet => r#"<a:solidFill><a:schemeClr val="tx2"/></a:solidFill>"#,
        Ink::Strong => r#"<a:solidFill><a:schemeClr val="accent1"/></a:solidFill>"#,
        Ink::OnStrong => r#"<a:solidFill><a:schemeClr val="bg1"/></a:solidFill>"#,
    }
}
