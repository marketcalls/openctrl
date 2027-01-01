//! How the slides look, in plain numbers. The owner may still change it, so all of it stands here and nowhere else, and whoever writes
//! the file takes every size and every color from here.
//!
//! It is drawn on a sheet of 640 by 360. A slide has 13.333 by 7.5 inches, so 1 on the sheet is [`POINTS`] or [`EMU`] in the file.

use serde::{Deserialize, Serialize};

pub const SHEET: (f32, f32) = (640.0, 360.0);
pub const POINTS: f32 = 1.5;
/// The unit inside the file.
pub const EMU: i64 = 19_050;
/// Nothing but a picture comes closer to the end of the sheet, on any side.
pub const EDGE: f32 = 40.0;

/// Both are on every Windows and every Mac. Scripts that they do not have get a font of their system.
pub const TITLE_FONT: &str = "Georgia";
pub const TEXT_FONT: &str = "Arial";

/// How a text is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letters {
    pub size: f32,
    pub line: f32,
    /// Between two letters, as a share of the size.
    pub spacing: f32,
}

const fn letters(size: f32, line: f32, spacing: f32) -> Letters {
    Letters {
        size,
        line,
        spacing,
    }
}

/// "Larger" is one step up and "smaller" one step down. A text that is too long goes down by itself, at most so many steps, and then
/// onto a second slide.
pub const STEP: f32 = 1.15;
pub const STEPS_TO_FIT: i32 = 2;
/// So small can a text become that only has a word too long for its line. At half the size a word in one piece still reads better than
/// one that goes on in the next line.
pub const STEPS_TO_KEEP_WORDS: i32 = 4;
/// A table can be so many steps smaller, which is about 12 points. Its rows are there to be compared, and a part of them on a second slide
/// cannot be.
pub const STEPS_TO_FIT_A_TABLE: i32 = 5;

/// The first slide, and a last one with nothing but a title and a line below it. They are filled with the strong color.
pub const FIRST_TITLE: Letters = letters(54.0, 60.0, -0.02);
pub const FIRST_UNDER: Letters = letters(18.0, 26.0, 0.0);
/// At least so much is free between the two.
pub const ABOVE_FIRST_UNDER: f32 = 20.0;

/// At the top left of all others, and as wide as on the first one.
pub const TITLE: Letters = letters(28.0, 34.0, -0.01);
pub const TITLE_WIDTH: f32 = 560.0;
/// A longer title becomes smaller until it is not higher than so many of its usual lines.
pub const MOST_TITLE_LINES: f32 = 3.0;
/// The same beside a picture, where the lines are short.
pub const MOST_TITLE_LINES_BESIDE_PICTURE: f32 = 4.0;
/// The line below the title stands so far under it, in the quiet color.
pub const ABOVE_UNDER: f32 = 6.0;
pub const MOST_UNDER_LINES: f32 = 2.0;
/// At the bottom in the quiet color: on the left the name of the presentation, on the right the number of the slide.
pub const FOOT: Letters = letters(11.0, 14.0, 0.0);

/// What stands between the title and the foot is in the middle of the room there, and keeps at least so much away from both.
pub const AROUND_BLOCK: f32 = 16.0;

/// A point, the text beside a number and the text beside a picture.
pub const TEXT: Letters = letters(18.0, 25.0, 0.0);
pub const BETWEEN_POINTS: f32 = 14.0;
/// So much further right than the title.
pub const POINTS_BEGIN: f32 = 140.0;
/// Before each point, in the strong color.
pub const DASH: &str = "\u{2013}";
pub const DASH_WIDTH: f32 = 14.0;
pub const BEHIND_DASH: f32 = 14.0;
pub const POINT_WIDTH: f32 = 380.0;

pub const BETWEEN_COLUMNS: f32 = 40.0;
/// The line below the head of a column and below the first row of a table, in the strong color. Both heads are bold.
pub const HEAD_LINE: f32 = 2.0;
/// On both sides of the line below the head of a column.
pub const AROUND_HEAD_LINE: f32 = 10.0;
pub const BETWEEN_POINTS_IN_COLUMNS: f32 = 10.0;

pub const NUMBER: Letters = letters(120.0, 110.0, -0.04);
pub const BESIDE_NUMBER: f32 = 24.0;
pub const ABOUT_WIDTH: f32 = 230.0;

pub const CELL: Letters = letters(16.0, 22.0, 0.0);
/// Between the text of a cell and the next column.
pub const BESIDE_CELL: f32 = 10.0;
/// Above and below the text of a cell.
pub const AROUND_CELL: f32 = 9.0;
/// Below every other row of a table.
pub const ROW_LINE: f32 = 1.0;
/// As a share of the width of each other column: 140 to 210.
pub const FIRST_COLUMN: f32 = 2.0 / 3.0;

/// At the right, as high as the slide.
pub const PICTURE_WIDTH: f32 = 300.0;
pub const WIDTH_BESIDE_PICTURE: f32 = 270.0;

/// The same texts in Indian scripts, Arabic and others, as drawn in Tamil. They fill more of their line, so the letters are a little
/// smaller and the lines higher. They have no spacing: it would tear joined letters apart.
pub mod others {
    use super::{Letters, letters};

    pub const FIRST_TITLE: Letters = letters(42.0, 62.0, 0.0);
    pub const FIRST_UNDER: Letters = letters(18.0, 28.0, 0.0);
    pub const TITLE: Letters = letters(25.0, 38.0, 0.0);
    pub const FOOT: Letters = letters(11.0, 16.0, 0.0);
    pub const TEXT: Letters = letters(17.0, 28.0, 0.0);
    pub const BETWEEN_POINTS: f32 = 12.0;
    pub const NUMBER: Letters = letters(90.0, 135.0, 0.0);
    pub const CELL: Letters = letters(15.0, 24.0, 0.0);
}

/// One of three sets of colors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    #[default]
    Day,
    Night,
    Garden,
}

/// As in `0xRRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    pub ground: u32,
    pub text: u32,
    pub quiet: u32,
    pub line: u32,
    pub strong: u32,
    /// For what stands on the strong color.
    pub on_strong: u32,
}

impl Look {
    pub const ALL: [Look; 3] = [Look::Day, Look::Night, Look::Garden];
    /// What they look like, for the AI, which chooses one.
    pub const ABOUT: &str =
        "Colors: day is white with blue, night is black with yellow, garden is cream with green.";

    /// What the AI calls it.
    pub fn word(self) -> &'static str {
        match self {
            Look::Day => "day",
            Look::Night => "night",
            Look::Garden => "garden",
        }
    }

    pub fn colors(self) -> Colors {
        match self {
            Look::Day => Colors {
                ground: 0xFF_FF_FF,
                text: 0x14_16_1A,
                quiet: 0x5A_60_6B,
                line: 0xD5_D8_DE,
                strong: 0x1F_3F_D6,
                on_strong: 0xFF_FF_FF,
            },
            Look::Night => Colors {
                ground: 0x12_12_12,
                text: 0xF4_F4_F2,
                quiet: 0xB4_B4_B0,
                line: 0x3A_3A_3A,
                strong: 0xFF_C5_3D,
                on_strong: 0x12_12_12,
            },
            Look::Garden => Colors {
                ground: 0xF1_EF_E6,
                text: 0x1C_2A_23,
                quiet: 0x56_64_5C,
                line: 0xD3_CF_C0,
                strong: 0x1F_4D_3A,
                on_strong: 0xF1_EF_E6,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How clearly one color stands on the other, as the rules for the web measure it: from 1 to 21, and text needs 4.5.
    fn contrast(one: u32, other: u32) -> f64 {
        let light = |color: u32| {
            let part = |shift: u32| {
                let value = f64::from((color >> shift) & 0xFF) / 255.0;
                match value <= 0.03928 {
                    true => value / 12.92,
                    false => ((value + 0.055) / 1.055).powf(2.4),
                }
            };
            0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0)
        };
        let (one, other) = (light(one) + 0.05, light(other) + 0.05);
        one.max(other) / one.min(other)
    }

    #[test]
    fn everything_can_be_read_in_every_set_of_colors() {
        for look in Look::ALL {
            let colors = look.colors();
            for (what, on, color) in [
                ("text", colors.ground, colors.text),
                ("quiet", colors.ground, colors.quiet),
                ("strong", colors.ground, colors.strong),
                ("on strong", colors.strong, colors.on_strong),
            ] {
                let contrast = contrast(on, color);
                assert!(contrast >= 4.5, "{look:?}, {what}: {contrast:.1}");
            }
        }
    }

    #[test]
    fn nothing_is_wider_than_the_sheet() {
        let inside = SHEET.0 - EDGE;
        for (what, end) in [
            ("title", EDGE + TITLE_WIDTH),
            (
                "points",
                EDGE + POINTS_BEGIN + DASH_WIDTH + BEHIND_DASH + POINT_WIDTH,
            ),
            (
                "picture",
                EDGE + WIDTH_BESIDE_PICTURE + PICTURE_WIDTH - EDGE,
            ),
        ] {
            assert!(end <= inside, "{what}: {end}");
        }
        assert_eq!(SHEET.0 * POINTS, 960.0, "13.333 inches");
        assert_eq!(SHEET.1 * POINTS, 540.0, "7.5 inches");
        assert_eq!(SHEET.0 as i64 * EMU, 12_192_000);
        assert_eq!(SHEET.1 as i64 * EMU, 6_858_000);
    }

    #[test]
    fn a_look_has_the_same_word_everywhere() {
        for look in Look::ALL {
            assert_eq!(serde_json::to_value(look).unwrap(), look.word());
            assert!(Look::ABOUT.contains(look.word()));
        }
    }
}
