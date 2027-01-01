//! What each effect looks like at first, and how its settings are changed. A percent of the person is a part from 0 to 1 here.

use crate::sheet::{
    Background, Border, Caption, Curl, Edges, Filter, Light, Replaced, SharedPicture, Slant,
    Spotlight, Watermark, Whole, WholeShadow,
};
use openctrl_core::editor::{
    Amount, Area, At, Color, Corner, EdgeForm, Effect, EffectSetting, FilterKind, Side, Sides,
};

#[cfg(test)]
mod tests;

impl Whole {
    /// Puts an effect on, or changes it if it is on already. Settings of other effects are passed over.
    ///
    /// `place` is for a spotlight and for replacing a color only in a part. A spotlight without a place does not go on, because
    /// nobody could say where its light should fall.
    pub fn set(&mut self, effect: Effect, settings: &[EffectSetting], place: Option<Area>) {
        let place = place.filter(has_room);
        match effect {
            Effect::Shadow => change(&mut self.shadow, settings, WholeShadow::with),
            Effect::Border => change(&mut self.border, settings, Border::with),
            Effect::Edges => change(&mut self.edges, settings, Edges::with),
            Effect::Caption => change(&mut self.caption, settings, Caption::with),
            Effect::Slant => change(&mut self.slant, settings, Slant::with),
            Effect::PageCurl => change(&mut self.curl, settings, Curl::with),
            Effect::LightAndColor => change(&mut self.light, settings, Light::with),
            Effect::Filter => change(&mut self.filter, settings, Filter::with),
            Effect::ReplaceColor => {
                change(&mut self.replaced, settings, Replaced::with);
                if let (Some(replaced), Some(place)) = (&mut self.replaced, place) {
                    replaced.only_in = Some(place);
                }
            }
            Effect::Spotlight => {
                if let Some(area) = place.or(self.spotlight.map(|light| light.area)) {
                    let light = self.spotlight.unwrap_or_else(|| Spotlight::on(area));
                    self.spotlight = Some(changed(
                        Spotlight { area, ..light },
                        settings,
                        Spotlight::with,
                    ));
                }
            }
            Effect::Watermark => change(&mut self.watermark, settings, Watermark::with),
            Effect::Background => change(&mut self.background, settings, Background::with),
        }
    }

    pub fn take_off(&mut self, effect: Effect) {
        match effect {
            Effect::Shadow => self.shadow = None,
            Effect::Border => self.border = None,
            Effect::Edges => self.edges = None,
            Effect::Caption => self.caption = None,
            Effect::Slant => self.slant = None,
            Effect::PageCurl => self.curl = None,
            Effect::LightAndColor => self.light = None,
            Effect::Filter => self.filter = None,
            Effect::ReplaceColor => self.replaced = None,
            Effect::Spotlight => self.spotlight = None,
            Effect::Watermark => self.watermark = None,
            Effect::Background => self.background = None,
        }
    }
}

fn change<T: Default>(
    effect: &mut Option<T>,
    settings: &[EffectSetting],
    with: fn(T, &EffectSetting) -> T,
) {
    let now = effect.take().unwrap_or_default();
    *effect = Some(changed(now, settings, with));
}

fn changed<T>(now: T, settings: &[EffectSetting], with: fn(T, &EffectSetting) -> T) -> T {
    settings.iter().fold(now, with)
}

fn has_room(place: &Area) -> bool {
    let sound = [place.x, place.y, place.width, place.height]
        .iter()
        .all(|number| number.is_finite());
    sound && place.width > 0.0 && place.height > 0.0
}

/// From where to where an amount goes, and how much one press of a button does.
struct Range {
    low: f32,
    high: f32,
    step: f32,
}

/// Everything that a person says in percent.
const PERCENT: Range = Range::new(0.0, 100.0, 10.0);
/// Less and more of something, with the picture as it is in the middle.
const LESS_OR_MORE: Range = Range::new(-100.0, 100.0, 10.0);

impl Range {
    const fn new(low: f32, high: f32, step: f32) -> Range {
        Range { low, high, step }
    }

    /// A number that is none leaves it as it was.
    fn after(&self, now: f32, amount: Amount) -> f32 {
        let new = match amount {
            Amount::To(value) => value,
            Amount::Steps(steps) => now + steps * self.step,
        };
        if new.is_nan() {
            now
        } else {
            new.clamp(self.low, self.high)
        }
    }

    /// The same for what the person says in percent, and what is a part of 1 here.
    fn part_after(&self, now: f32, amount: Amount) -> f32 {
        let new = self.after(now * 100.0, amount) / 100.0;
        // So that it does not get another value by being counted in percent and back.
        if (new - now).abs() < 1e-6 { now } else { new }
    }
}

impl Default for WholeShadow {
    fn default() -> WholeShadow {
        WholeShadow {
            soft: 18.0,
            distance: 12.0,
            dark: 0.4,
        }
    }
}

impl WholeShadow {
    pub fn with(mut self, setting: &EffectSetting) -> WholeShadow {
        const FAR: Range = Range::new(0.0, 100.0, 4.0);
        match setting {
            EffectSetting::Soft(amount) => self.soft = FAR.after(self.soft, *amount),
            EffectSetting::Distance(amount) => self.distance = FAR.after(self.distance, *amount),
            EffectSetting::Dark(amount) => self.dark = PERCENT.part_after(self.dark, *amount),
            _ => {}
        }
        self
    }
}

impl Default for Border {
    fn default() -> Border {
        Border {
            color: Color::INK,
            width: 6.0,
        }
    }
}

impl Border {
    pub fn with(mut self, setting: &EffectSetting) -> Border {
        const WIDTH: Range = Range::new(1.0, 100.0, 2.0);
        match setting {
            EffectSetting::Color(color) => self.color = *color,
            EffectSetting::Width(amount) => self.width = WIDTH.after(self.width, *amount),
            _ => {}
        }
        self
    }
}

impl Default for Edges {
    fn default() -> Edges {
        Edges {
            form: EdgeForm::default(),
            sides: Sides::default(),
            size: 12.0,
        }
    }
}

impl Edges {
    pub fn with(mut self, setting: &EffectSetting) -> Edges {
        const SIZE: Range = Range::new(2.0, 100.0, 4.0);
        match setting {
            EffectSetting::Edge(form) => self.form = *form,
            EffectSetting::Sides(sides) => self.sides = *sides,
            EffectSetting::Size(amount) => self.size = SIZE.after(self.size, *amount),
            _ => {}
        }
        self
    }
}

impl Default for Caption {
    fn default() -> Caption {
        Caption {
            date: true,
            app: true,
            words: String::new(),
        }
    }
}

impl Caption {
    pub fn with(mut self, setting: &EffectSetting) -> Caption {
        match setting {
            EffectSetting::Date(on) => self.date = *on,
            EffectSetting::App(on) => self.app = *on,
            EffectSetting::Words(words) => self.words.clone_from(words),
            _ => {}
        }
        self
    }
}

impl Default for Slant {
    fn default() -> Slant {
        Slant {
            to: Side::Right,
            much: 0.2,
        }
    }
}

impl Slant {
    pub fn with(mut self, setting: &EffectSetting) -> Slant {
        match setting {
            EffectSetting::To(side) => self.to = *side,
            EffectSetting::Much(amount) => self.much = PERCENT.part_after(self.much, *amount),
            _ => {}
        }
        self
    }
}

impl Default for Curl {
    fn default() -> Curl {
        Curl {
            corner: Corner::BottomRight,
            size: 0.25,
        }
    }
}

impl Curl {
    /// The size is in percent of the picture, so that a corner looks the same in a small and in a large one.
    pub fn with(mut self, setting: &EffectSetting) -> Curl {
        const SIZE: Range = Range::new(5.0, 100.0, 5.0);
        match setting {
            EffectSetting::Corner(corner) => self.corner = *corner,
            EffectSetting::Size(amount) => self.size = SIZE.part_after(self.size, *amount),
            _ => {}
        }
        self
    }
}

impl Light {
    pub fn with(mut self, setting: &EffectSetting) -> Light {
        let (value, amount) = match setting {
            EffectSetting::Brightness(amount) => (&mut self.brightness, amount),
            EffectSetting::Contrast(amount) => (&mut self.contrast, amount),
            EffectSetting::Colorful(amount) => (&mut self.colorful, amount),
            EffectSetting::Tone(amount) => (&mut self.tone, amount),
            _ => return self,
        };
        *value = LESS_OR_MORE.part_after(*value, *amount);
        self
    }
}

impl Default for Filter {
    fn default() -> Filter {
        Filter {
            kind: FilterKind::default(),
            strength: 1.0,
        }
    }
}

impl Filter {
    pub fn with(mut self, setting: &EffectSetting) -> Filter {
        match setting {
            EffectSetting::Filter(kind) => self.kind = *kind,
            EffectSetting::Strength(amount) => {
                self.strength = PERCENT.part_after(self.strength, *amount);
            }
            _ => {}
        }
        self
    }
}

impl Default for Replaced {
    fn default() -> Replaced {
        Replaced {
            from: Color::WHITE,
            to: Color::BLUE,
            alike: 0.18,
            only_in: None,
        }
    }
}

impl Replaced {
    pub fn with(mut self, setting: &EffectSetting) -> Replaced {
        const ALIKE: Range = Range::new(0.0, 100.0, 5.0);
        match setting {
            EffectSetting::From(color) => self.from = *color,
            EffectSetting::Color(color) => self.to = *color,
            EffectSetting::Alike(amount) => self.alike = ALIKE.part_after(self.alike, *amount),
            EffectSetting::At(At::Everything) => self.only_in = None,
            _ => {}
        }
        self
    }
}

impl Spotlight {
    fn on(area: Area) -> Spotlight {
        Spotlight {
            area,
            round: true,
            dark: 0.62,
            bigger: 1.0,
        }
    }

    /// `Bigger` says how many times as big: 1.5 is one and a half times.
    pub fn with(mut self, setting: &EffectSetting) -> Spotlight {
        const BIGGER: Range = Range::new(1.0, 4.0, 0.25);
        match setting {
            EffectSetting::Round(round) => self.round = *round,
            EffectSetting::Dark(amount) => self.dark = PERCENT.part_after(self.dark, *amount),
            EffectSetting::Bigger(amount) => self.bigger = BIGGER.after(self.bigger, *amount),
            _ => {}
        }
        self
    }
}

impl Default for Watermark {
    fn default() -> Watermark {
        Watermark {
            words: String::new(),
            picture: None,
            corner: Corner::BottomRight,
            see_through: 0.3,
            size: 18.0,
        }
    }
}

impl Watermark {
    /// Words take the place of a picture. A `Picture` is only a name here: whoever can read the files of the person loads it and
    /// calls `with_picture`.
    pub fn with(mut self, setting: &EffectSetting) -> Watermark {
        const SIZE: Range = Range::new(8.0, 400.0, 4.0);
        match setting {
            EffectSetting::Words(words) => {
                self.words.clone_from(words);
                self.picture = None;
            }
            EffectSetting::Corner(corner) => self.corner = *corner,
            EffectSetting::SeeThrough(amount) => {
                self.see_through = PERCENT.part_after(self.see_through, *amount);
            }
            EffectSetting::Size(amount) => self.size = SIZE.after(self.size, *amount),
            _ => {}
        }
        self
    }

    pub fn with_picture(mut self, picture: SharedPicture) -> Watermark {
        // As high as a line of letters, nobody would know what it shows.
        const AT_LEAST: f32 = 48.0;
        self.size = self.size.max(AT_LEAST);
        self.picture = Some(picture);
        self
    }
}

impl Default for Background {
    fn default() -> Background {
        Background {
            color: Color::AMBER,
            room: 26.0,
            corners: 10.0,
        }
    }
}

impl Background {
    pub fn with(mut self, setting: &EffectSetting) -> Background {
        const ROOM: Range = Range::new(0.0, 400.0, 8.0);
        const CORNERS: Range = Range::new(0.0, 200.0, 4.0);
        match setting {
            EffectSetting::Color(color) => self.color = *color,
            EffectSetting::Room(amount) => self.room = ROOM.after(self.room, *amount),
            EffectSetting::Corners(amount) => self.corners = CORNERS.after(self.corners, *amount),
            _ => {}
        }
        self
    }
}
