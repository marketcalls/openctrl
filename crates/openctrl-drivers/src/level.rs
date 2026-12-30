//! How long a model may think, as far as it lets openctrl choose. A level that a model does not have is ignored by some services
//! and refused by others, so the nearest one is taken.

use crate::provider::Speaks;
use rig_core::catalog::{Catalog, ModelSpec};
use rig_core::completion::CompletionRequest;
use rig_core::completion::options::{Effort, Reasoning};
use rig_core::providers::registry::ProviderId;
use std::time::Duration;

const LEVELS: [Effort; 5] = [
    Effort::Low,
    Effort::Medium,
    Effort::High,
    Effort::XHigh,
    Effort::Max,
];
/// Of a model that nobody has read about yet. Its service knows no more than these for all of them.
const OF_A_NEW_GEMINI: [Effort; 3] = [Effort::Low, Effort::Medium, Effort::High];
/// Whoever thinks for so long may say nothing for minutes.
pub(crate) const LONG_SILENCE: Duration = Duration::from_secs(300);

/// The next lower one, or the lowest if there is none. `all` begins with the lowest.
pub(crate) fn nearest<T: Copy + PartialEq>(
    all: &[T],
    wanted: T,
    has: impl Fn(T) -> bool,
) -> Option<T> {
    let place = all.iter().position(|level| *level == wanted)?;
    let (lower, higher) = all.split_at(place + 1);
    let mut in_order = lower.iter().rev().chain(higher).copied();
    in_order.find(|level| has(*level))
}

/// Nothing if nobody has read about it yet.
fn known(speaks: Speaks, model: &str) -> Option<&'static ModelSpec> {
    let service = match speaks {
        Speaks::Anthropic => "anthropic",
        Speaks::OpenAi => "openai",
        Speaks::Gemini => "gemini",
        Speaks::OpenRouter | Speaks::Common => return None,
    };
    let service = ProviderId::catalog(service)?;
    Catalog::builtin().get_exact(service, model)
}

/// Nothing if nobody knows.
fn levels(speaks: Speaks, model: &str) -> Option<&'static [Effort]> {
    let levels = known(speaks, model).and_then(|model| model.reasoning.levels());
    levels.or((speaks == Speaks::Gemini).then_some(&OF_A_NEW_GEMINI))
}

/// Whether it makes a difference what the person chooses.
pub(crate) fn can_be_chosen(speaks: Speaks, model: &str) -> bool {
    match speaks {
        Speaks::OpenRouter | Speaks::Common => false,
        _ => levels(speaks, model).is_none_or(|levels| !levels.is_empty()),
    }
}

/// With a level that the model has, and no longer than it can write.
pub(crate) fn fitting(
    mut request: CompletionRequest,
    speaks: Speaks,
    model: &str,
) -> CompletionRequest {
    let most = known(speaks, model).and_then(|model| model.max_output_tokens);
    if let (Some(words), Some(most)) = (&mut request.max_tokens, most) {
        *words = (*words).min(most.into());
    }
    if let (Some(Reasoning::Effort(wanted)), Some(levels)) =
        (&request.options.reasoning, levels(speaks, model))
    {
        let level = nearest(&LEVELS, *wanted, |level| levels.contains(&level));
        request.options.reasoning = level.map(Reasoning::Effort);
    }
    request
}

/// How long the service may say nothing at all.
pub(crate) fn silence(request: &CompletionRequest, usual: Duration) -> Duration {
    match request.options.reasoning {
        Some(Reasoning::Effort(Effort::XHigh | Effort::Max)) => usual.max(LONG_SILENCE),
        _ => usual,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_lower_one_comes_before_a_higher_one() {
        let all = [1, 2, 3, 4, 5];
        for (wanted, there, taken) in [
            (3, &[1, 3, 5][..], Some(3)),
            (4, &[1, 3, 5], Some(3)),
            (2, &[3, 5], Some(3)),
            (5, &[1], Some(1)),
            (5, &[], None),
            (9, &[1], None),
        ] {
            let taken_now = nearest(&all, wanted, |level| there.contains(&level));
            assert_eq!(taken_now, taken, "{wanted} of {there:?}");
        }
    }

    #[test]
    fn a_request_fits_the_model() {
        let fits = |speaks, model: &str, wanted: Effort| {
            let ready = CompletionRequest::new("Save this file.");
            let ready = fitting(ready.max_tokens(64_000).reasoning(wanted), speaks, model);
            (ready.options.reasoning, ready.max_tokens)
        };
        let level = |level| Some(Reasoning::Effort(level));
        let gemini = fits(Speaks::Gemini, "gemini-new-9", Effort::Max);
        assert_eq!(gemini, (level(Effort::High), Some(64_000)));
        let older = fits(Speaks::Anthropic, "claude-opus-4-1", Effort::Max);
        assert_eq!(older, (None, Some(32_000)));
        // Nobody knows what it takes, so it gets what the person wanted.
        let new = fits(Speaks::Anthropic, "claude-new-9", Effort::Max);
        assert_eq!(new, (level(Effort::Max), Some(64_000)));
    }

    #[test]
    fn it_is_known_where_the_choice_makes_no_difference() {
        for (speaks, model, can) in [
            (Speaks::Anthropic, "claude-opus-4-6", true),
            (Speaks::Anthropic, "claude-haiku-4-5", false),
            (Speaks::Anthropic, "claude-new-9", true),
            (Speaks::Gemini, "gemini-new-9", true),
            (Speaks::OpenRouter, "maker/model", false),
            (Speaks::Common, "model", false),
        ] {
            assert_eq!(can_be_chosen(speaks, model), can, "{model}");
        }
    }
}
