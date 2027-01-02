//! What changes the whole picture, such as a border or a shadow. Nothing of it touches the picture itself. What each effect looks
//! like at first and how its settings change stands in `whole_settings`. Here is what needs the picture and its marks.

use super::look::ALREADY;
use super::{Editor, Stop};
use crate::sheet::{Caption, Spotlight, Whole};
use openctrl_core::editor::{At, Effect, EffectSetting, Tool};

/// Of a part of the picture that nobody chose, for a spotlight.
const MIDDLE: f32 = 0.5;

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
            Effect::Spotlight if whole.spotlight.is_none() => {
                whole.spotlight = Some(self.usual_light());
            }
            Effect::ReplaceColor if whole.replaced.is_none() => {
                let is_from = |it: &EffectSetting| matches!(it, EffectSetting::From(_));
                let is_to = |it: &EffectSetting| matches!(it, EffectSetting::Color(_));
                if !settings.iter().any(is_from) || !settings.iter().any(is_to) {
                    let words = "Say both colors, for example: replace white by blue.";
                    return Err(Stop::Not(words.into()));
                }
            }
            _ => {}
        }
        // Whoever wants words below it has not asked for the date, too.
        let is_new_caption = effect == Effect::Caption && whole.caption.is_none();
        if is_new_caption {
            whole.caption = Some(Caption {
                date: false,
                app: false,
                words: String::new(),
            });
        }
        whole.set(effect, settings, area);
        if is_new_caption && whole.caption.as_ref().is_some_and(says_nothing) {
            whole.caption = Some(Caption::default());
        }
        if effect == Effect::Watermark {
            self.check_watermark(&mut whole, settings)?;
        }
        let has = whole == self.now.sheet.whole;
        self.now.sheet.whole = whole;
        if has && !settings.is_empty() {
            return Err(Stop::Not(ALREADY.into()));
        }
        Ok(effect.name().into())
    }

    /// On the chosen mark, or else in the middle.
    fn usual_light(&self) -> Spotlight {
        let picture = self.picture();
        let bounds = self.bounds_of(&self.now.chosen);
        let middle = super::shape::sized(
            picture.center(),
            (picture.width * MIDDLE, picture.height * MIDDLE),
        );
        Spotlight {
            area: bounds.shared_with(&picture).unwrap_or(middle),
            ..Spotlight::default()
        }
    }

    /// A picture comes by its name, and only those of the person are known. One that shows nothing could not be seen.
    fn check_watermark(&self, whole: &mut Whole, settings: &[EffectSetting]) -> Result<(), Stop> {
        let Some(mut mark) = whole.watermark.take() else {
            return Ok(());
        };
        for setting in settings {
            if let EffectSetting::Picture(name) = setting {
                mark = mark.with_picture(self.own_picture(name)?);
            }
        }
        if mark.words.trim().is_empty() && mark.picture.is_none() {
            let words = "Say what the watermark shows, for example: watermark Draft.";
            return Err(Stop::Not(words.into()));
        }
        whole.watermark = Some(mark);
        Ok(())
    }

    pub(super) fn take_off(&mut self, effect: Effect) -> Result<String, Stop> {
        let whole = &mut self.now.sheet.whole;
        let before = whole.clone();
        whole.take_off(effect);
        let was_on = *whole != before;
        let name = effect.name();
        if was_on {
            Ok(format!("{name} is off"))
        } else {
            Err(Stop::Not(format!("{name} is not on.")))
        }
    }
}

fn says_nothing(caption: &Caption) -> bool {
    !caption.date && !caption.app && caption.words.trim().is_empty()
}
