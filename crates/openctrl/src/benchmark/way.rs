//! Who decides during a measurement, and where a decision model is asked. So all five ways can be compared, and the settings of the
//! person stay as they are.

use super::stopwatch::{Mark, Stopwatch};
use openctrl_core::ai::{
    AiTrouble, DecisionModel, DecisionRequest, Goal, Pick, Picked, Sorted, Sure, Usage,
};
use openctrl_core::decisions::{Deciding, DecisionsFrom};
use openctrl_core::screen::Signal;
use openctrl_core::settings::Settings;
use std::sync::Arc;
use std::time::Instant;

const NAME: &str = "OPENCTRL_BENCH_DECIDES";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wanted {
    pub way: Deciding,
    /// The first one that there is a key for, if nobody names one.
    pub from: Option<DecisionsFrom>,
}

/// As "decisions_first/gemini", in the words of the settings. Without it, the AI decides alone, whatever the person chose: whoever
/// compares two results wants them to have been made in the same way.
pub fn wanted() -> Result<Wanted, String> {
    let wanted = std::env::var(NAME).ok();
    wanted.map_or(Ok(Wanted::default()), |words| {
        read(&words).ok_or_else(|| {
            format!(
                "{NAME} is not understood: {words}. It has to be like \"decisions_first/gemini\"."
            )
        })
    })
}

fn read(words: &str) -> Option<Wanted> {
    let (way, from) = match words.split_once('/') {
        Some((way, from)) => (way, Some(serde_json::from_value(from.into()).ok()?)),
        None => (words, None),
    };
    let way = serde_json::from_value(way.into()).ok()?;
    Some(Wanted { way, from })
}

pub fn with_wanted_way(settings: Settings, Wanted { way, from }: Wanted) -> Settings {
    Settings {
        decides: way,
        decisions_from: from,
        ..settings
    }
}

/// Tells the stopwatch of the first question and of the first sure press.
pub struct Timed {
    pub model: Arc<dyn DecisionModel>,
    pub watch: Arc<Stopwatch>,
}

impl Timed {
    fn hears(&self, pick: Sure<Pick>) {
        if let Some(Pick::Press(_)) = pick.if_sure(self.model.from()) {
            self.watch.mark(Mark::Hears, Instant::now());
        }
    }
}

impl DecisionModel for Timed {
    fn from(&self) -> DecisionsFrom {
        self.model.from()
    }

    fn pick(
        &self,
        request: &DecisionRequest,
        goal: Goal,
        signal: &Signal,
    ) -> Result<Picked, AiTrouble> {
        self.watch.mark(Mark::Asks, Instant::now());
        let picked = self.model.pick(request, goal, signal)?;
        self.hears(picked.pick);
        Ok(picked)
    }

    fn sort(&self, request: &DecisionRequest, signal: &Signal) -> Result<Sorted, AiTrouble> {
        self.watch.mark(Mark::Asks, Instant::now());
        let sorted = self.model.sort(request, signal)?;
        self.hears(sorted.pick);
        Ok(sorted)
    }

    fn used(&self) -> Usage {
        self.model.used()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_and_every_source_can_be_measured() {
        for way in [
            ("ai_only", Deciding::AiOnly),
            ("ai_only_as_before", Deciding::AiOnlyAsBefore),
            ("decisions_first", Deciding::DecisionsFirst),
            ("together", Deciding::Together),
            ("sort_first", Deciding::SortFirst),
        ] {
            let (words, way) = way;
            assert_eq!(read(words), Some(Wanted { way, from: None }));
            for from in DecisionsFrom::ALL {
                let source = serde_json::json!(from);
                let words = format!("{words}/{}", source.as_str().unwrap());
                let from = Some(from);
                assert_eq!(read(&words), Some(Wanted { way, from }), "{words}");
            }
        }
    }

    #[test]
    fn what_the_person_chose_does_not_change_what_is_measured() {
        let chosen = Settings {
            decides: Deciding::SortFirst,
            decisions_from: Some(DecisionsFrom::OpenAi),
            ..Settings::default()
        };
        let measured = with_wanted_way(chosen.clone(), Wanted::default());
        assert_eq!(measured.decides, Deciding::AiOnly);
        assert_eq!(measured.decisions_from, None);
        let wanted = read("together/gemini").unwrap();
        let measured = with_wanted_way(chosen, wanted);
        assert_eq!(measured.decides, Deciding::Together);
        assert_eq!(measured.decisions_from, Some(DecisionsFrom::Gemini));
    }

    /// Or a wrong letter would measure the standard under another name.
    #[test]
    fn what_is_not_understood_is_no_way() {
        for words in [
            "",
            "fast",
            "decisions_first/",
            "decisions_first/else",
            "/gemini",
        ] {
            assert_eq!(read(words), None, "{words}");
        }
    }
}
