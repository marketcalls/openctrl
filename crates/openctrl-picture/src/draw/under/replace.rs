//! Another color for everything that has one color, with the light and the dark that it has.

use super::paint::{mixed, repaint};
use crate::pixels::edge::smooth;
use crate::pixels::sane;
use crate::sheet::Replaced;
use openctrl_core::editor::Color;
use std::f32::consts::PI;
use tiny_skia::Pixmap;

/// With less than this a color is a gray, and its hue says nothing. In the dark nobody sees a hue that is a little stronger.
const GRAY: f32 = 0.035;
const DARK_GRAY: f32 = 0.09;

pub(super) fn replace(picture: &mut Pixmap, replaced: &Replaced) {
    let change = Change::new(replaced);
    repaint(picture, replaced.only_in, |color| change.of(color));
}

/// How bright a color is, and how far it goes to red or green, and to yellow or blue. In these numbers the same step looks the same
/// everywhere, and a color with less light keeps its hue.
#[derive(Clone, Copy)]
struct Seen {
    bright: f32,
    red: f32,
    yellow: f32,
}

impl Seen {
    fn of([red, green, blue]: [f32; 3]) -> Seen {
        let [r, g, b] = [red, green, blue].map(to_light);
        let long = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let middle = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let short = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        Seen {
            bright: 0.210_454_26 * long + 0.793_617_8 * middle - 0.004_072_047 * short,
            red: 1.977_998_5 * long - 2.428_592_2 * middle + 0.450_593_7 * short,
            yellow: 0.025_904_037 * long + 0.782_771_77 * middle - 0.808_675_77 * short,
        }
    }

    fn color(self) -> [f32; 3] {
        let long = self.bright + 0.396_337_78 * self.red + 0.215_803_76 * self.yellow;
        let middle = self.bright - 0.105_561_346 * self.red - 0.063_854_17 * self.yellow;
        let short = self.bright - 0.089_484_18 * self.red - 1.291_485_5 * self.yellow;
        let [l, m, s] = [long, middle, short].map(|part| part * part * part);
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
            -0.004_196_086 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
        .map(from_light)
    }

    fn strong(self) -> f32 {
        self.red.hypot(self.yellow)
    }

    fn is_gray(self) -> bool {
        self.strong() < if self.bright < 0.35 { DARK_GRAY } else { GRAY }
    }
}

/// A number in a file is not how much light it means.
fn to_light(part: f32) -> f32 {
    if part <= 0.040_45 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    }
}

fn from_light(light: f32) -> f32 {
    let light = light.clamp(0.0, 1.0);
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

struct Change {
    from: Seen,
    to: Seen,
    alike: f32,
}

impl Change {
    fn new(replaced: &Replaced) -> Change {
        let seen = |Color(red, green, blue): Color| {
            Seen::of([red, green, blue].map(|cell| f32::from(cell) / 255.0))
        };
        Change {
            from: seen(replaced.from),
            to: seen(replaced.to),
            alike: sane(replaced.alike, 0.0, 1.0),
        }
    }

    fn of(&self, color: [f32; 3]) -> [f32; 3] {
        let is = Seen::of(color);
        // How much of the old color is in it, and how sure it is that it belongs to it.
        let (part, sure) = if self.from.is_gray() {
            (1.0, self.sure_of_gray(is))
        } else {
            self.sure_of_hue(is)
        };
        if sure <= 0.0 {
            return color;
        }
        let lighter = (self.to.bright - self.from.bright) * part.min(1.0);
        let new = Seen {
            bright: (is.bright + lighter).clamp(0.0, 1.0),
            red: is.red + (self.to.red - self.from.red) * part,
            yellow: is.yellow + (self.to.yellow - self.from.yellow) * part,
        };
        mixed(color, new.color(), sure)
    }

    /// Whether a distance still counts, from 1 for certain to 0.
    fn near(&self, distance: f32) -> f32 {
        // Also with "not alike at all", the color itself is replaced.
        let most = self.alike.max(0.004);
        if self.alike >= 1.0 {
            return 1.0;
        }
        1.0 - smooth((distance - most) / (most * 0.3))
    }

    /// A gray is another one as soon as it is lighter or darker.
    fn sure_of_gray(&self, is: Seen) -> f32 {
        let color = (is.red - self.from.red).hypot(is.yellow - self.from.yellow) * 6.0;
        self.near(((is.bright - self.from.bright) * 1.5).hypot(color))
    }

    /// A color with its light and dark has one hue. A soft edge holds only a part of it, and so it gets only a part of the new one.
    fn sure_of_hue(&self, is: Seen) -> (f32, f32) {
        let strong = self.from.strong();
        let (red, yellow) = (self.from.red / strong, self.from.yellow / strong);
        let along = is.red * red + is.yellow * yellow;
        let beside = (is.yellow * red - is.red * yellow).abs();
        let part = (along / strong).max(0.0);
        let sure = self.near(beside.atan2(along) / PI * 1.5);
        // A pale color and a much stronger one may have the same hue, and are other ones all the same.
        let pale = smooth((part - 0.3 * (1.0 - self.alike)) / 0.2);
        let stronger = smooth((part - 2.0 - self.alike) / 0.5);
        (part, sure * pale * (1.0 - stronger))
    }
}
