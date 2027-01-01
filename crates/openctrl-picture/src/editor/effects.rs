//! What changes the whole picture, such as a border or a shadow. Nothing of it touches the picture itself.

use super::look::changed;
use super::{Editor, Stop};
use crate::sheet::{
    Background, Border, Caption, Curl, Edges, Filter, Light, Replaced, Slant, Spotlight, Watermark,
    Whole, WholeShadow,
};
use openctrl_core::editor::{
    Amount, Area, At, Color, Corner, EdgeForm, Effect, EffectSetting, FilterKind, Side, Sides, Tool,
};
use std::ops::RangeInclusive;

/// In points.
const ROOM: RangeInclusive<f32> = 0.0..=400.0;
const FALL: RangeInclusive<f32> = 0.0..=100.0;
const WIDTH: RangeInclusive<f32> = 1.0..=100.0;
const SIZE: RangeInclusive<f32> = 4.0..=400.0;
const LETTERS: RangeInclusive<f32> = 6.0..=400.0;
const PERCENT: RangeInclusive<f32> = 0.0..=100.0;
const BOTH_WAYS: RangeInclusive<f32> = -100.0..=100.0;
const BIGGER: RangeInclusive<f32> = 1.0..=4.0;
/// Of a part of the picture that nobody chose, for a spotlight.
const MIDDLE: f32 = 0.5;

/// A part from 0 to 1, which a person says in percent.
fn part(value: &mut f32, by: Amount) {
    *value = changed(*value * 100.0, by, PERCENT, 10.0) / 100.0;
}

/// The same from -1 to 1.
fn both_ways(value: &mut f32, by: Amount) {
    *value = changed(*value * 100.0, by, BOTH_WAYS, 10.0) / 100.0;
}

fn points(value: &mut f32, by: Amount, limits: RangeInclusive<f32>, step: f32) {
    *value = changed(*value, by, limits, step);
}

impl Editor {
    /// Puts it on, or changes it if it is there.
    pub(super) fn effect(
        &mut self,
        effect: Effect,
        settings: &[EffectSetting],
    ) -> Result<String, Stop> {
        // The place is looked up first, because it can lead to a question.
        let at = settings.iter().find_map(|setting| match setting {
            EffectSetting::At(at) => Some(at),
            _ => None,
        });
        let area = match at {
            Some(At::Everything) => None,
            Some(at) => Some(self.area_at(at, Tool::Area)?),
            None => self.now.part.as_ref().map(|part| part.bounds()),
        };
        let mut whole = self.now.sheet.whole.clone();
        match effect {
            Effect::Spotlight => {
                let usual = self.usual_light(area);
                spotlight(whole.spotlight.get_or_insert(usual), area, settings);
            }
            Effect::ReplaceColor => {
                let everywhere = matches!(at, Some(At::Everything));
                whole.replaced = Some(replaced(whole.replaced, area, everywhere, settings)?);
            }
            Effect::Watermark => {
                let mut mark = whole.watermark.take().unwrap_or_else(usual_watermark);
                self.watermark(&mut mark, settings)?;
                whole.watermark = Some(mark);
            }
            _ => others(&mut whole, effect, settings),
        }
        let has = whole == self.now.sheet.whole;
        self.now.sheet.whole = whole;
        if has && !settings.is_empty() {
            return Err(Stop::Not(
                "It is like that already, or it goes no further.".into(),
            ));
        }
        Ok(effect.name().into())
    }

    /// On the chosen part or mark, or else in the middle.
    fn usual_light(&self, area: Option<Area>) -> Spotlight {
        let chosen = || {
            let bounds = self.bounds_of(&self.now.chosen);
            bounds.shared_with(&self.picture())
        };
        let picture = self.picture();
        let middle = super::shape::sized(
            picture.center(),
            (picture.width * MIDDLE, picture.height * MIDDLE),
        );
        Spotlight {
            area: area.or_else(chosen).unwrap_or(middle),
            round: false,
            dark: 0.6,
            bigger: 1.0,
        }
    }

    fn watermark(&self, mark: &mut Watermark, settings: &[EffectSetting]) -> Result<(), Stop> {
        for setting in settings {
            match setting {
                EffectSetting::Words(words) => {
                    mark.words.clone_from(words);
                    mark.picture = None;
                }
                EffectSetting::Picture(name) => mark.picture = Some(self.own_picture(name)?),
                EffectSetting::Corner(corner) => mark.corner = *corner,
                EffectSetting::SeeThrough(by) => part(&mut mark.see_through, *by),
                EffectSetting::Size(by) => points(&mut mark.size, *by, LETTERS, 4.0),
                _ => {}
            }
        }
        if mark.words.trim().is_empty() && mark.picture.is_none() {
            let words = "Say what the watermark shows, for example: watermark Draft.";
            return Err(Stop::Not(words.into()));
        }
        Ok(())
    }

    pub(super) fn take_off(&mut self, effect: Effect) -> Result<String, Stop> {
        let whole = &mut self.now.sheet.whole;
        let was_on = match effect {
            Effect::Shadow => whole.shadow.take().is_some(),
            Effect::Border => whole.border.take().is_some(),
            Effect::Edges => whole.edges.take().is_some(),
            Effect::Caption => whole.caption.take().is_some(),
            Effect::Slant => whole.slant.take().is_some(),
            Effect::PageCurl => whole.curl.take().is_some(),
            Effect::LightAndColor => whole.light.take().is_some(),
            Effect::Filter => whole.filter.take().is_some(),
            Effect::ReplaceColor => whole.replaced.take().is_some(),
            Effect::Spotlight => whole.spotlight.take().is_some(),
            Effect::Watermark => whole.watermark.take().is_some(),
            Effect::Background => whole.background.take().is_some(),
        };
        let name = effect.name();
        if was_on {
            Ok(format!("{name} is off"))
        } else {
            Err(Stop::Not(format!("{name} is not on.")))
        }
    }
}

/// Those that need to know nothing but their settings.
fn others(whole: &mut Whole, effect: Effect, settings: &[EffectSetting]) {
    match effect {
        Effect::Shadow => shadow(&mut whole.shadow, settings),
        Effect::Border => border(&mut whole.border, settings),
        Effect::Edges => edges(&mut whole.edges, settings),
        Effect::Caption => caption(&mut whole.caption, settings),
        Effect::Slant => slant(&mut whole.slant, settings),
        Effect::PageCurl => curl(&mut whole.curl, settings),
        Effect::LightAndColor => light(&mut whole.light, settings),
        Effect::Filter => filter(&mut whole.filter, settings),
        Effect::Background => background(&mut whole.background, settings),
        Effect::ReplaceColor | Effect::Spotlight | Effect::Watermark => {}
    }
}

fn shadow(on: &mut Option<WholeShadow>, settings: &[EffectSetting]) {
    let it = on.get_or_insert(WholeShadow {
        soft: 24.0,
        distance: 10.0,
        dark: 0.35,
    });
    for setting in settings {
        match setting {
            EffectSetting::Soft(by) => points(&mut it.soft, *by, FALL, 4.0),
            EffectSetting::Distance(by) => points(&mut it.distance, *by, FALL, 4.0),
            EffectSetting::Dark(by) => part(&mut it.dark, *by),
            _ => {}
        }
    }
}

fn border(on: &mut Option<Border>, settings: &[EffectSetting]) {
    let it = on.get_or_insert(Border {
        color: Color::INK,
        width: 2.0,
    });
    for setting in settings {
        match setting {
            EffectSetting::Color(color) => it.color = *color,
            EffectSetting::Width(by) => points(&mut it.width, *by, WIDTH, 2.0),
            _ => {}
        }
    }
}

fn edges(on: &mut Option<Edges>, settings: &[EffectSetting]) {
    let it = on.get_or_insert(Edges {
        form: EdgeForm::Torn,
        sides: Sides::All,
        size: 12.0,
    });
    for setting in settings {
        match setting {
            EffectSetting::Edge(form) => it.form = *form,
            EffectSetting::Sides(sides) => it.sides = *sides,
            EffectSetting::Size(by) => points(&mut it.size, *by, SIZE, 4.0),
            _ => {}
        }
    }
}

fn caption(on: &mut Option<Caption>, settings: &[EffectSetting]) {
    let is_new = on.is_none();
    let it = on.get_or_insert(Caption {
        date: false,
        app: false,
        words: String::new(),
    });
    for setting in settings {
        match setting {
            EffectSetting::Date(shows) => it.date = *shows,
            EffectSetting::App(shows) => it.app = *shows,
            EffectSetting::Words(words) => it.words.clone_from(words),
            _ => {}
        }
    }
    // One that says nothing could not be seen.
    if is_new && !it.date && !it.app && it.words.trim().is_empty() {
        (it.date, it.app) = (true, true);
    }
}

fn slant(on: &mut Option<Slant>, settings: &[EffectSetting]) {
    let it = on.get_or_insert(Slant {
        to: Side::Right,
        much: 0.3,
    });
    for setting in settings {
        match setting {
            EffectSetting::To(side) => it.to = *side,
            EffectSetting::Much(by) => part(&mut it.much, *by),
            _ => {}
        }
    }
}

fn curl(on: &mut Option<Curl>, settings: &[EffectSetting]) {
    let it = on.get_or_insert(Curl {
        corner: Corner::BottomRight,
        size: 60.0,
    });
    for setting in settings {
        match setting {
            EffectSetting::Corner(corner) => it.corner = *corner,
            EffectSetting::Size(by) => points(&mut it.size, *by, SIZE, 10.0),
            _ => {}
        }
    }
}

fn light(on: &mut Option<Light>, settings: &[EffectSetting]) {
    let it = on.get_or_insert_with(Light::default);
    for setting in settings {
        match setting {
            EffectSetting::Brightness(by) => both_ways(&mut it.brightness, *by),
            EffectSetting::Contrast(by) => both_ways(&mut it.contrast, *by),
            EffectSetting::Colorful(by) => both_ways(&mut it.colorful, *by),
            EffectSetting::Tone(by) => both_ways(&mut it.tone, *by),
            _ => {}
        }
    }
}

fn filter(on: &mut Option<Filter>, settings: &[EffectSetting]) {
    let it = on.get_or_insert(Filter {
        kind: FilterKind::Gray,
        strength: 1.0,
    });
    for setting in settings {
        match setting {
            EffectSetting::Filter(kind) => it.kind = *kind,
            EffectSetting::Strength(by) | EffectSetting::Much(by) => part(&mut it.strength, *by),
            _ => {}
        }
    }
}

fn background(on: &mut Option<Background>, settings: &[EffectSetting]) {
    let it = on.get_or_insert(Background {
        color: Color::AMBER,
        room: 48.0,
        corners: 8.0,
    });
    for setting in settings {
        match setting {
            EffectSetting::Color(color) => it.color = *color,
            EffectSetting::Room(by) => points(&mut it.room, *by, ROOM, 8.0),
            EffectSetting::Corners(by) => points(&mut it.corners, *by, FALL, 2.0),
            _ => {}
        }
    }
}

fn spotlight(it: &mut Spotlight, area: Option<Area>, settings: &[EffectSetting]) {
    it.area = area.unwrap_or(it.area);
    for setting in settings {
        match setting {
            EffectSetting::Round(round) => it.round = *round,
            EffectSetting::Dark(by) => part(&mut it.dark, *by),
            EffectSetting::Bigger(by) => it.bigger = changed(it.bigger, *by, BIGGER, 0.25),
            _ => {}
        }
    }
}

fn replaced(
    old: Option<Replaced>,
    area: Option<Area>,
    everywhere: bool,
    settings: &[EffectSetting],
) -> Result<Replaced, Stop> {
    let color = |is_from: bool| {
        settings.iter().find_map(|setting| match setting {
            EffectSetting::From(color) if is_from => Some(*color),
            EffectSetting::Color(color) if !is_from => Some(*color),
            _ => None,
        })
    };
    let from = color(true).or(old.map(|it| it.from));
    let to = color(false).or(old.map(|it| it.to));
    let (Some(from), Some(to)) = (from, to) else {
        let words = "Say both colors, for example: replace white by blue.";
        return Err(Stop::Not(words.into()));
    };
    let mut new = Replaced {
        from,
        to,
        alike: old.map_or(0.15, |it| it.alike),
        only_in: area
            .or(old.and_then(|it| it.only_in))
            .filter(|_| !everywhere),
    };
    for setting in settings {
        if let EffectSetting::Alike(by) = setting {
            new.alike = changed(new.alike * 100.0, *by, PERCENT, 5.0) / 100.0;
        }
    }
    Ok(new)
}

fn usual_watermark() -> Watermark {
    Watermark {
        words: String::new(),
        picture: None,
        corner: Corner::BottomRight,
        see_through: 0.5,
        size: 24.0,
    }
}
