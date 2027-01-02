//! The font for each script that the fonts of the look do not have.
//!
//! Every system brings others along. If the file names one that is not there, a presentation app says that it is missing, and the
//! lines come out as high as those of another one. So the file names one that this computer has. Somebody who gets the file may not
//! have it. Then their system takes one of its own.

use crate::script::LINE_OF_APP;
use openctrl_picture::Letters;
use std::collections::HashSet;

/// One that has the letters of a script.
#[derive(Debug, PartialEq)]
pub struct Font {
    pub name: &'static str,
    /// How high a line of it is where nobody asks for more, as a share of the size. The file says the height of a line as a share of
    /// this.
    pub line: f32,
}

/// Of the fonts that Windows uses for its own windows, and of their brothers for other scripts.
pub const USUAL: f32 = 1.33;

pub const fn font(name: &'static str, line: f32) -> Font {
    Font { name, line }
}

/// It is on every Windows and every Mac.
pub const ARIAL: &[Font] = &[font("Arial", LINE_OF_APP)];

/// The fonts of this computer, by their names.
pub struct Fonts(HashSet<String>);

impl Fonts {
    pub fn of(letters: &Letters) -> Fonts {
        Fonts(letters.names().into_iter().collect())
    }

    /// The first one that is here. Without any of them it is the first one, which comes with Windows.
    pub fn pick(&self, fonts: &'static [Font]) -> Option<&'static Font> {
        let is_here = |font: &&Font| self.0.contains(font.name);
        fonts.iter().find(is_here).or(fonts.first())
    }
}

#[cfg(test)]
impl Fonts {
    /// As if only these were here.
    pub fn only(names: &[&str]) -> Fonts {
        Fonts(names.iter().map(|it| (*it).to_owned()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_that_is_here_goes_before_one_that_is_not() {
        const TWO: &[Font] = &[font("Of Windows", 1.3), font("Of a Mac", 1.5)];
        let pick = |names: &[&str]| Fonts::only(names).pick(TWO).map(|it| it.name);
        assert_eq!(pick(&["Of a Mac"]), Some("Of a Mac"));
        assert_eq!(pick(&["Of a Mac", "Of Windows"]), Some("Of Windows"));
        assert_eq!(pick(&["Another one"]), Some("Of Windows"));
        assert_eq!(Fonts::only(&[]).pick(&[]), None);
    }

    /// Otherwise the app says above every slide that a font is missing. For one script of India a Mac only has a font that it hides.
    #[test]
    #[cfg(target_os = "macos")]
    fn a_mac_has_a_font_for_the_scripts_of_india() {
        use crate::script::SCRIPTS;
        let fonts = Fonts::of(&Letters::new());
        let is_indian = |font: &Font| font.name == "Nirmala UI";
        let indian = SCRIPTS.iter().filter(|it| it.fonts.iter().any(is_indian));
        let found = indian.filter_map(|it| fonts.pick(it.fonts));
        let found: Vec<_> = found.filter(|it| fonts.0.contains(it.name)).collect();
        // All twelve where somebody has installed the one of Windows.
        assert!(found.len() >= 11, "{found:?}");
    }
}
