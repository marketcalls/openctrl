//! The colors and fonts that the app offers for this presentation. A chart or a text that somebody adds later gets them from here.

use super::xml::{HEADER, safe};
use crate::script::{SCRIPTS, Slot};
use crate::writing::Writing;
use openctrl_core::slides::Look;
use openctrl_core::slides::look::{Colors, TEXT_FONT, TITLE_FONT};

/// The name under which the app lists them.
const NAME: &str = "openctrl";

/// Which color of the theme is the ground, the text and so on. The same in every look, see [`colors`].
pub const COLOR_MAP: &str = r#"<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#;

pub fn theme(look: Look, writing: &Writing) -> String {
    format!(
        r#"{HEADER}<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="{NAME}"><a:themeElements>{}{}{}</a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>"#,
        colors(look),
        fonts(writing),
        shapes()
    )
}

/// The format calls the color of the text "dark" and the ground "light", and in a look on black it is the other way around. A file
/// could also exchange them in the map, but then the preview of macOS draws white letters on white.
fn colors(look: Look) -> String {
    let Colors {
        ground,
        text,
        quiet,
        line,
        strong,
        on_strong: _,
    } = look.colors();
    // Six colors for a chart. The look has only one of its own, so the others are made of it and of those around it.
    let all = [
        ("dk1", text),
        ("lt1", ground),
        ("dk2", quiet),
        ("lt2", line),
        ("accent1", strong),
        ("accent2", quiet),
        ("accent3", mixed(strong, ground)),
        ("accent4", mixed(strong, text)),
        ("accent5", mixed(quiet, ground)),
        ("accent6", mixed(quiet, strong)),
        ("hlink", strong),
        ("folHlink", quiet),
    ];
    let all =
        all.map(|(name, color)| format!(r#"<a:{name}><a:srgbClr val="{color:06X}"/></a:{name}>"#));
    let all = all.concat();
    format!(r#"<a:clrScheme name="{NAME}">{all}</a:clrScheme>"#)
}

fn mixed(one: u32, other: u32) -> u32 {
    let part = |shift: u32| {
        let value = (one >> shift & 0xFF) + (other >> shift & 0xFF);
        (value / 2) << shift
    };
    part(16) | part(8) | part(0)
}

/// Every one of the three fonts has to be there, also without a name. A file without one of them is called damaged.
fn fonts(writing: &Writing) -> String {
    let others = SCRIPTS.iter().filter_map(|script| {
        let (tag, font) = (script.tag, writing.font_of(script)?.name);
        // These are found by the font of the run.
        (script.slot == Slot::Complex)
            .then(|| format!(r#"<a:font script="{tag}" typeface="{font}"/>"#))
    });
    let others: String = others.collect();
    let set = |tag: &str, font: &str| {
        format!(
            r#"<a:{tag}><a:latin typeface="{font}"/><a:ea typeface="{}"/><a:cs typeface="{}"/>{others}</a:{tag}>"#,
            safe(writing.east_font.unwrap_or_default()),
            safe(writing.complex_font)
        )
    };
    format!(
        r#"<a:fontScheme name="{NAME}">{}{}</a:fontScheme>"#,
        set("majorFont", TITLE_FONT),
        set("minorFont", TEXT_FONT)
    )
}

/// How shapes look that somebody adds: flat, in three strengths of their line. The format wants three of each.
fn shapes() -> String {
    const FILL: &str = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    const EFFECT: &str = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    let lines: String = [6350, 12700, 19050]
        .map(|width| {
            format!(
                r#"<a:ln w="{width}" cap="flat" cmpd="sng" algn="ctr">{FILL}<a:prstDash val="solid"/><a:miter lim="800000"/></a:ln>"#
            )
        })
        .concat();
    let (fills, effects) = (FILL.repeat(3), EFFECT.repeat(3));
    format!(
        r#"<a:fmtScheme name="{NAME}"><a:fillStyleLst>{fills}</a:fillStyleLst><a:lnStyleLst>{lines}</a:lnStyleLst><a:effectStyleLst>{effects}</a:effectStyleLst><a:bgFillStyleLst>{fills}</a:bgFillStyleLst></a:fmtScheme>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stands_on_the_strong_color_has_the_color_of_the_ground() {
        // The theme has no place for a color of its own there, so a look with another one needs a change in `ink`.
        for look in Look::ALL {
            assert_eq!(look.colors().on_strong, look.colors().ground, "{look:?}");
        }
    }

    #[test]
    fn the_other_colors_of_a_chart_lie_between_those_of_the_look() {
        assert_eq!(mixed(0xFF_00_10, 0x01_FE_20), 0x80_7F_18);
    }
}
