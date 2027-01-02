//! Who decides what comes next: the AI alone, or a decision model together with it. And where that model is.

use serde::{Deserialize, Serialize};

/// How openctrl decides, as the person chose it. Whatever is a matter of safety is the same in all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Deciding {
    /// Whatever openctrl cannot do by itself is for the AI. It is told that openctrl waits and checks by itself, so it is asked less
    /// often.
    #[default]
    AiOnly,
    /// As it was in version 0.3, where the AI did not hear that.
    AiOnlyAsBefore,
    /// The decision model picks each press. The AI gets what that one is not sure of, what is held back, and what is more than a press.
    DecisionsFirst,
    /// Both are asked at the same moment. The first sure answer counts, and the other one is dropped.
    Together,
    /// The decision model says first who gets the order, and then that one does it.
    SortFirst,
}

impl Deciding {
    /// In the order in which a person sees them.
    pub const ALL: [Deciding; 5] = [
        Deciding::AiOnly,
        Deciding::AiOnlyAsBefore,
        Deciding::DecisionsFirst,
        Deciding::Together,
        Deciding::SortFirst,
    ];

    /// For the person.
    pub fn name(self) -> &'static str {
        match self {
            Deciding::AiOnly => "AI only",
            Deciding::AiOnlyAsBefore => "AI only, as before",
            Deciding::DecisionsFirst => "Decisions first",
            Deciding::Together => "AI and decisions together",
            Deciding::SortFirst => "Sort first",
        }
    }

    pub fn group(self) -> DecidingWith {
        match self {
            Deciding::AiOnly | Deciding::AiOnlyAsBefore => DecidingWith::AiOnly,
            Deciding::DecisionsFirst | Deciding::Together | Deciding::SortFirst => {
                DecidingWith::AiAndDecisions
            }
        }
    }
}

/// What the five ways have in common, two and three of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecidingWith {
    /// The standard. It needs nothing besides the AI.
    AiOnly,
    /// What is recommended. It needs a key for a decision model.
    AiAndDecisions,
}

impl DecidingWith {
    pub const ALL: [DecidingWith; 2] = [DecidingWith::AiOnly, DecidingWith::AiAndDecisions];

    /// For the person.
    pub fn name(self) -> &'static str {
        match self {
            DecidingWith::AiOnly => "AI only",
            DecidingWith::AiAndDecisions => "AI + Decisions",
        }
    }
}

/// Where a decision model is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionsFrom {
    Gemini,
    #[serde(rename = "openai")]
    OpenAi,
    #[serde(rename = "gemini_over_openrouter")]
    GeminiOverOpenRouter,
    #[serde(rename = "openai_over_openrouter")]
    OpenAiOverOpenRouter,
    #[serde(rename = "jev_over_openrouter")]
    JevOverOpenRouter,
}

impl DecisionsFrom {
    /// In the order in which a person sees them.
    pub const ALL: [DecisionsFrom; 5] = [
        DecisionsFrom::Gemini,
        DecisionsFrom::OpenAi,
        DecisionsFrom::GeminiOverOpenRouter,
        DecisionsFrom::OpenAiOverOpenRouter,
        DecisionsFrom::JevOverOpenRouter,
    ];

    /// For the person.
    pub fn name(self) -> &'static str {
        match self {
            DecisionsFrom::Gemini => "Gemini",
            DecisionsFrom::OpenAi => "OpenAI",
            DecisionsFrom::GeminiOverOpenRouter => "Gemini over OpenRouter",
            DecisionsFrom::OpenAiOverOpenRouter => "OpenAI over OpenRouter",
            DecisionsFrom::JevOverOpenRouter => "Jev over OpenRouter",
        }
    }

    pub fn key(self) -> KeyOf {
        match self {
            DecisionsFrom::Gemini => KeyOf::Google,
            DecisionsFrom::OpenAi => KeyOf::OpenAi,
            DecisionsFrom::GeminiOverOpenRouter
            | DecisionsFrom::OpenAiOverOpenRouter
            | DecisionsFrom::JevOverOpenRouter => KeyOf::OpenRouter,
        }
    }

    /// The same model with the key of this company. Nothing if that one does not have it.
    pub fn with_key_of(self, whose: KeyOf) -> Option<DecisionsFrom> {
        use DecisionsFrom::{Gemini, GeminiOverOpenRouter, OpenAi, OpenAiOverOpenRouter};
        let same: &[DecisionsFrom] = match self {
            Gemini | GeminiOverOpenRouter => &[Gemini, GeminiOverOpenRouter],
            OpenAi | OpenAiOverOpenRouter => &[OpenAi, OpenAiOverOpenRouter],
            DecisionsFrom::JevOverOpenRouter => &[DecisionsFrom::JevOverOpenRouter],
        };
        same.iter().copied().find(|it| it.key() == whose)
    }

    /// From here on, an answer of this model counts as sure, where 1 is completely sure. Each model is wrong in its own way, so this was
    /// set for each one on a pretend computer: a little more than it was with the surest wrong press there.
    pub fn sure_from(self) -> f64 {
        match self {
            DecisionsFrom::Gemini | DecisionsFrom::GeminiOverOpenRouter => 0.92,
            DecisionsFrom::OpenAi | DecisionsFrom::OpenAiOverOpenRouter => 0.97,
            DecisionsFrom::JevOverOpenRouter => 0.96,
        }
    }
}

/// Whose key a decision model needs. Somebody who uses this company for their AI with a key needs no second one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyOf {
    Google,
    OpenAi,
    OpenRouter,
}

impl KeyOf {
    /// For the person, such as in "Google key".
    pub fn name(self) -> &'static str {
        match self {
            KeyOf::Google => "Google",
            KeyOf::OpenAi => "OpenAI",
            KeyOf::OpenRouter => "OpenRouter",
        }
    }
}

/// Gemini before OpenAI before Jev. Each one is asked at its own company first, because then one company less gets the order.
const BY_ITSELF: [DecisionsFrom; 5] = [
    DecisionsFrom::Gemini,
    DecisionsFrom::GeminiOverOpenRouter,
    DecisionsFrom::OpenAi,
    DecisionsFrom::OpenAiOverOpenRouter,
    DecisionsFrom::JevOverOpenRouter,
];

/// Where the decision model is asked now. Nothing means that the AI decides alone, and then nothing goes to any of them. `keys` are
/// those that are there. The sign-in of a coding agent is none.
pub fn decides_from(
    deciding: Deciding,
    chosen: Option<DecisionsFrom>,
    keys: &[KeyOf],
) -> Option<DecisionsFrom> {
    decides_from_without(deciding, chosen, keys, &[])
}

/// The same while some of them do not work, such as without credit. The next one takes their place, and after the last one the AI
/// decides alone.
pub fn decides_from_without(
    deciding: Deciding,
    chosen: Option<DecisionsFrom>,
    keys: &[KeyOf],
    not_working: &[DecisionsFrom],
) -> Option<DecisionsFrom> {
    if deciding.group() == DecidingWith::AiOnly {
        return None;
    }
    let works = |it: &DecisionsFrom| keys.contains(&it.key()) && !not_working.contains(it);
    match chosen {
        // Otherwise a company that they did not choose would get their order.
        Some(chosen) => Some(chosen).filter(works),
        None => BY_ITSELF.into_iter().find(works),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DecisionsFrom::{
        Gemini, GeminiOverOpenRouter, JevOverOpenRouter, OpenAi, OpenAiOverOpenRouter,
    };

    const WITH_DECISIONS: [Deciding; 3] = [
        Deciding::DecisionsFirst,
        Deciding::Together,
        Deciding::SortFirst,
    ];

    #[test]
    fn there_are_five_ways_to_decide_in_two_groups() {
        let names = |with: DecidingWith| {
            let ways = Deciding::ALL.into_iter().filter(|it| it.group() == with);
            ways.map(Deciding::name).collect::<Vec<_>>()
        };
        assert_eq!(
            DecidingWith::ALL.map(|with| (with.name(), names(with))),
            [
                ("AI only", vec!["AI only", "AI only, as before"]),
                (
                    "AI + Decisions",
                    vec!["Decisions first", "AI and decisions together", "Sort first"]
                ),
            ]
        );
        assert_eq!(Deciding::default(), Deciding::AiOnly);
    }

    #[test]
    fn decisions_come_from_five_sources_with_three_keys() {
        assert_eq!(
            DecisionsFrom::ALL.map(|it| (it.name(), it.key().name(), it.sure_from())),
            [
                ("Gemini", "Google", 0.92),
                ("OpenAI", "OpenAI", 0.97),
                ("Gemini over OpenRouter", "OpenRouter", 0.92),
                ("OpenAI over OpenRouter", "OpenRouter", 0.97),
                ("Jev over OpenRouter", "OpenRouter", 0.96),
            ]
        );
    }

    #[test]
    fn a_router_has_the_same_models() {
        for (from, whose, expected) in [
            (Gemini, KeyOf::OpenRouter, Some(GeminiOverOpenRouter)),
            (GeminiOverOpenRouter, KeyOf::Google, Some(Gemini)),
            (OpenAi, KeyOf::OpenRouter, Some(OpenAiOverOpenRouter)),
            (OpenAiOverOpenRouter, KeyOf::OpenAi, Some(OpenAi)),
            (
                JevOverOpenRouter,
                KeyOf::OpenRouter,
                Some(JevOverOpenRouter),
            ),
            (JevOverOpenRouter, KeyOf::Google, None),
            (Gemini, KeyOf::OpenAi, None),
        ] {
            assert_eq!(from.with_key_of(whose), expected, "{from:?} {whose:?}");
        }
    }

    /// Nobody wants to be asked for a key as long as one is there that works.
    #[test]
    fn without_a_choice_the_first_model_with_a_key_decides() {
        for deciding in WITH_DECISIONS {
            let from = |keys: &[KeyOf]| decides_from(deciding, None, keys);
            let (google, openai, router) = (KeyOf::Google, KeyOf::OpenAi, KeyOf::OpenRouter);
            assert_eq!(from(&[router, openai, google]), Some(Gemini));
            assert_eq!(from(&[router, openai]), Some(GeminiOverOpenRouter));
            assert_eq!(from(&[router]), Some(GeminiOverOpenRouter));
            assert_eq!(from(&[openai]), Some(OpenAi));
            assert_eq!(from(&[]), None, "the AI does it alone");
        }
        let mut all = BY_ITSELF.to_vec();
        all.sort_by_key(|it| DecisionsFrom::ALL.iter().position(|one| one == it));
        assert_eq!(all, DecisionsFrom::ALL, "nobody is missing");
    }

    /// Whoever chose one company does not want another one to get what they say.
    #[test]
    fn what_the_person_chose_is_never_replaced_by_another_one() {
        let every = [KeyOf::Google, KeyOf::OpenAi, KeyOf::OpenRouter];
        for deciding in WITH_DECISIONS {
            for chosen in DecisionsFrom::ALL {
                assert_eq!(decides_from(deciding, Some(chosen), &every), Some(chosen));
                let others: Vec<_> = every.into_iter().filter(|it| *it != chosen.key()).collect();
                assert_eq!(decides_from(deciding, Some(chosen), &others), None);
            }
        }
    }

    /// A key without credit is still a key. Then the next one in the same order is asked, and never one that the person did not choose.
    #[test]
    fn the_next_one_takes_the_place_of_one_that_does_not_work() {
        let keys = [KeyOf::Google, KeyOf::OpenRouter];
        let from = |chosen, silent: &[DecisionsFrom]| {
            decides_from_without(Deciding::DecisionsFirst, chosen, &keys, silent)
        };
        assert_eq!(from(None, &[]), Some(Gemini));
        assert_eq!(from(None, &[Gemini]), Some(GeminiOverOpenRouter));
        let silent = [Gemini, GeminiOverOpenRouter];
        assert_eq!(from(None, &silent), Some(OpenAiOverOpenRouter));
        assert_eq!(from(None, &DecisionsFrom::ALL), None, "the AI alone");
        assert_eq!(from(Some(Gemini), &[Gemini]), None);
        assert_eq!(
            from(Some(JevOverOpenRouter), &silent),
            Some(JevOverOpenRouter)
        );
    }

    #[test]
    fn with_the_ai_alone_no_decision_model_is_used_whatever_keys_there_are() {
        let every = [KeyOf::Google, KeyOf::OpenAi, KeyOf::OpenRouter];
        for deciding in [Deciding::AiOnly, Deciding::AiOnlyAsBefore] {
            for chosen in [
                None,
                Some(Gemini),
                Some(OpenAiOverOpenRouter),
                Some(JevOverOpenRouter),
            ] {
                assert_eq!(decides_from(deciding, chosen, &every), None);
            }
        }
    }
}
