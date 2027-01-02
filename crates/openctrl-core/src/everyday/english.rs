//! The English of everyday orders. The patterns are without "the", "my" and "please", and [`fits`](super::fits) tells how to read
//! them.

use super::{Said, Why, dial, fits, found, keys, known, plays, scroll, window};
use crate::action::{Dial, Direction, Position};
use crate::answer::only_number;
use crate::command::{Meaning, bare};
use crate::local::{Local, Playing, without_amount};
use crate::spoken::plain_words;
use crate::touch::Wanted;
use std::slice;

/// One more step of something. So "a bit", "again" and the same words twice change nothing about it.
const STEPS: &[Said] = &[
    (
        keys(Wanted::ZoomIn),
        &[
            "zoom in|closer [closer|further]",
            "zoom in|into [on] [this|whole] page",
            "zoom [this] page in",
            "make [this|whole] page bigger|larger",
        ],
    ),
    (
        keys(Wanted::ZoomOut),
        &[
            "zoom out [further]",
            "zoom out [of] [this|whole] page",
            "zoom [this] page out",
            "make [this|whole] page smaller",
        ],
    ),
    (
        scroll(Direction::Down),
        &[
            "scroll further down",
            "scroll down further",
            "scroll [this] page down",
            "scroll down [on|in] this page",
            "move [this] page down",
        ],
    ),
    (
        scroll(Direction::Up),
        &[
            "scroll further up",
            "scroll up further",
            "scroll [this] page up",
            "scroll up [on|in] this page",
            "move [this] page up",
        ],
    ),
    (
        dial(Dial::Louder),
        &[
            "sound|volume|audio louder|higher",
            "make sound|volume|audio|music higher",
            "bring|take|push|pull sound|volume|audio up",
            "bring|take|push|pull up sound|volume|audio",
        ],
    ),
    (
        dial(Dial::Quieter),
        &[
            "sound|volume|audio quieter|lower|softer",
            "make sound|volume|audio|music lower|softer",
            "bring|take|push|pull sound|volume|audio down",
            "bring|take|push|pull down sound|volume|audio",
        ],
    ),
    (
        dial(Dial::Brighter),
        &[
            "screen|display brighter",
            "[screen|display] brightness higher",
            "bring|take|push|pull [screen|display] brightness up",
            "bring|take|push|pull up [screen|display] brightness",
        ],
    ),
    (
        dial(Dial::Darker),
        &[
            "screen|display darker|dimmer",
            "[screen|display] brightness lower",
            "bring|take|push|pull [screen|display] brightness down",
            "bring|take|push|pull down [screen|display] brightness",
        ],
    ),
];

/// These say how much, and mean a step only because of that. "Go down" alone can be about a list, and "volume" about anything.
const WITH_AMOUNT: &[Said] = &[
    (
        scroll(Direction::Down),
        &["go|move down a [little|tiny] bit|little [more|further]"],
    ),
    (
        scroll(Direction::Up),
        &["go|move up a [little|tiny] bit|little [more|further]"],
    ),
    (
        dial(Dial::Louder),
        &[
            "[a] [little] [bit] more volume|sound",
            "volume|sound [a] [little] [bit] more",
        ],
    ),
    (
        dial(Dial::Quieter),
        &[
            "[a] [little] [bit] less volume|sound",
            "volume|sound [a] [little] [bit] less",
        ],
    ),
    (
        dial(Dial::Brighter),
        &["[a] [little] [bit] more brightness"],
    ),
    (dial(Dial::Darker), &["[a] [little] [bit] less brightness"]),
];

/// About the page or the window.
const PAGES: &[Said] = &[
    (
        keys(Wanted::NormalSize),
        &[
            "make|set|put|bring [this] page|zoom [back] [to] normal|actual [size] [again]",
            "[go] back to normal|actual size|zoom",
            "normal|actual size again",
            "normal zoom [again]",
            "zoom [back] to normal|actual [size] [again]",
            "reset [page] zoom [level]",
            "zoom [back] to 100 [percent]",
            "set|put zoom [back] to 100 [percent]",
        ],
    ),
    (keys(Wanted::CloseThis), &["close this"]),
    (
        keys(Wanted::CloseTab),
        &["close this page|webpage|website|site"],
    ),
    (
        keys(Wanted::ReopenTab),
        &[
            "open that|closed tab again",
            "open last|previous closed tab [again]",
            "reopen|restore [that|last|previous] [closed] tab [again]",
            "bring|get back [that|last] [closed] tab",
            "bring|get [that|last] [closed] tab back",
            "open|reopen tab [that] i [just] closed [again]",
        ],
    ),
    (
        keys(Wanted::NewTab),
        &[
            "open|make|start another|one [more] [new] tab",
            "open up a new tab",
        ],
    ),
    (
        keys(Wanted::Back),
        &["go back a|1 page", "[go|take] [me] back to previous page"],
    ),
    (
        keys(Wanted::Reload),
        &[
            "load|reload|refresh [this] page again",
            "reload|refresh [this] page once more",
        ],
    ),
    (
        keys(Wanted::Top),
        &["[go|scroll|take] [me] [all] [way] [back] up|back to [very] top [of] [this] [page]"],
    ),
    (
        keys(Wanted::Bottom),
        &["[go|scroll|take] [me] [all] [way] [back] down to [very] bottom|end [of] [this] [page]"],
    ),
    (
        keys(Wanted::FullScreenVideo),
        &[
            "make|put|show|play|watch|turn [me] [this] video|film|movie [in|on|to|into] full|whole screen [mode]",
            "make|put|show|play|watch|turn [me] [this] video|film|movie [in|on|to|into] fullscreen [mode]",
            "[this] video|film|movie [in|on] full screen [mode]",
            "[this] video|film|movie [in|on] fullscreen [mode]",
            "full screen [for|of] [this] video|film|movie",
        ],
    ),
    (
        window(Position::FullScreen),
        &["[go] back to|in|into full screen [mode]"],
    ),
    (
        window(Position::Minimized),
        &[
            "[this] window minimize|minimise",
            "minimize|minimise this app",
        ],
    ),
    (
        window(Position::Full),
        &[
            "[this] window maximize|maximise",
            "maximize|maximise this app",
            "make [this] window [as] big as possible",
            "make [this] window fill [whole|entire] screen",
        ],
    ),
    (
        keys(Wanted::Print),
        &[
            "take|make [me] [a|one|1] print [out] of this [page|document]",
            "print out this [page|document]",
            "print this [page|document] out",
            "print [one|1|a] copy [of] [this] [page|document]",
        ],
    ),
    (
        dial(Dial::OpenScreenshot),
        &["open|show screenshot i took|made|saved"],
    ),
];

/// About the sound, the light and what plays.
const DIALS: &[Said] = &[
    (
        dial(Dial::DarkMode),
        &[
            "switch|go|change|turn|set [it|everything|computer|screen|system] back to dark mode [again]",
            "set|put|turn [computer|screen|system] [in|into|to] dark mode [again]",
            "[back] to dark mode [again]",
            "dark mode again",
            "use dark mode [again]",
            "bring [back] dark mode [back]",
            "[turn|switch] dark mode back on",
            "turn|switch back on dark mode",
        ],
    ),
    (
        dial(Dial::LightMode),
        &[
            "switch|go|change|turn|set [it|everything|computer|screen|system] back to light mode [again]",
            "set|put|turn [computer|screen|system] [in|into|to] light mode [again]",
            "[back] to light mode [again]",
            "light mode again",
            "use light mode [again]",
            "bring [back] light mode [back]",
            "[turn|switch] light mode back on",
            "turn|switch back on light mode",
        ],
    ),
    (
        plays(Playing::GoesOn),
        &[
            "continue|resume|unpause [with] [this] music|song|track|video|film|movie|playback",
            "continue|resume|keep playing [it|this] [music|song|track|video|film|movie]",
            "go on playing [this] [music|song|track|video|film|movie]",
            "start playing again",
            "let [this] music|song|track|video|film|movie go|play on",
            "let [this] music|song|track|video|film|movie continue",
        ],
    ),
    (
        plays(Playing::Stops),
        &[
            "stop|pause|halt [this] music|song|track|video|film|movie|playback",
            "stop|pause playing [this] [music|song|track|video|film|movie]",
            "turn|switch off [this] music|song|track",
            "turn|switch [this] music|song|track off",
            "[this] music|song|track off",
        ],
    ),
    (
        dial(Dial::NextTrack),
        &[
            "go|skip|switch|change|move [on] to next song|track",
            "put [on] next song|track",
            "start next song|track",
        ],
    ),
    (
        dial(Dial::PreviousTrack),
        &[
            "go|skip|switch|change|move [back] to previous song|track",
            "go|skip|switch back to last song|track",
            "[put|play] previous song|track again",
            "play last song|track again",
            "go|skip back a|one|1 song|track",
            "back to previous|last song|track",
        ],
    ),
    (
        dial(Dial::SoundOff),
        &[
            "mute everything|all",
            "mute [all] sound|volume|audio|computer|laptop completely|fully|totally",
            "mute [whole|entire] computer|laptop",
            "put|set sound|volume|audio|computer|laptop on|to mute",
            "silence [this] computer|laptop|sound",
        ],
    ),
    (
        dial(Dial::SoundOn),
        &[
            "turn|switch|take off mute",
            "turn|switch|take mute off",
            "unmute everything|again",
            "unmute sound|volume|audio again",
            "sound|volume|audio back on",
            "turn|switch sound|volume|audio back on",
            "turn|switch back on sound|volume|audio",
        ],
    ),
    (
        dial(Dial::Volume(100)),
        &[
            "[set|put|turn|make] volume|sound [up] [to|at|on] full|max|maximum",
            "full|max|maximum volume|sound",
            "turn volume|sound all way up",
            "turn volume|sound up all way",
        ],
    ),
    (
        dial(Dial::Volume(50)),
        &["[set|put|turn] volume|sound [to|at] half", "half volume"],
    ),
    (
        dial(Dial::Brightness(100)),
        &[
            "[set|put|turn|make] [screen|display] brightness [up] [to|at|on] full|max|maximum",
            "full|max|maximum [screen] brightness",
            "turn [screen|display] brightness all way up",
            "turn [screen|display] brightness up all way",
        ],
    ),
    (
        dial(Dial::Brightness(50)),
        &[
            "[set|put|turn] [screen|display] brightness [to|at] half",
            "half brightness",
        ],
    ),
];

/// Certain only together with the reason.
const WITH_REASON: &[(Why, Said)] = &[
    // How "unmute" is heard.
    (
        Why::TooQuiet,
        (
            dial(Dial::SoundOn),
            &["on mute [it|this|sound]", "un mute [it|this|sound]"],
        ),
    ),
    // Alone, it is for the task that runs.
    (Why::TooLoud, (plays(Playing::Stops), &["pause"])),
    // "Make the text bigger" alone can be about the chosen words of a document.
    (
        Why::TooSmall,
        (
            keys(Wanted::ZoomIn),
            &[
                "make it|this|them|text|letters|words|font|everything bigger|larger",
                "make text|letters|words|font size bigger|larger",
                "bigger|larger",
            ],
        ),
    ),
    (
        Why::TooBig,
        (
            keys(Wanted::ZoomOut),
            &[
                "make it|this|them|text|letters|words|font|everything smaller",
                "make text|letters|words|font size smaller",
                "smaller",
            ],
        ),
    ),
];

const REASONS: &[(Why, &[&str])] = &[
    (
        Why::TooQuiet,
        &[
            "[because|as|since] i cant|cannot|dont hear [it|this|anything|much]",
            "[because|as|since] i can not|hardly|barely hear [it|this|anything]",
            "[because|as|since] i hear nothing",
            "[because|as|since] its|it|sound|volume [is] [too|so|very] quiet|low|soft",
        ],
    ),
    (
        Why::TooLoud,
        &[
            "[because|as|since] its|it|sound|volume|music [is] [too|so|very] loud",
            "[because|as|since] i cant|cannot hear myself|you|him|her|them",
            "[because|as|since] i [have] [got] a|another call",
            "[because|as|since] im in|on a call|meeting",
            "[because|as|since] i am in|on a call|meeting",
            "[because|as|since] im|i [am] getting a call",
            "[because|as|since] [a] call is coming [in]",
            "[because|as|since] phone is ringing",
            "[because|as|since] someone|somebody is calling [me]",
        ],
    ),
    (
        Why::TooSmall,
        &[
            "[because|as|since] its|it|this|text|font [is] too|so|very small|tiny",
            "[because|as|since] letters|words [are] too|so|very small|tiny",
            "[because|as|since] i cant|cannot read it|this|that|them",
        ],
    ),
    (
        Why::TooBig,
        &[
            "[because|as|since] its|it|this|text|font [is] too|so|very big|large|huge",
            "[because|as|since] letters|words [are] too|so|very big|large|huge",
        ],
    ),
    (
        Why::TooDark,
        &[
            "[because|as|since] its|it|screen|display [is] too|so|very dark|dim",
            "[because|as|since] i cant|cannot see anything|much",
        ],
    ),
    (
        Why::TooBright,
        &[
            "[because|as|since] its|it|screen|display [is] too|so|very bright",
            "[because|as|since] eyes hurt",
            "[because|as|since] it hurts eyes",
        ],
    ),
    (
        Why::ByMistake,
        &[
            "[because|as|since] i [have] closed it by mistake|accident",
            "[because|as|since] i accidentally closed it",
            "[because|as|since] i closed it accidentally",
            "[because|as|since] i didnt mean|want to close it",
        ],
    ),
];

/// What people in India put behind everything they say, also in English. In front, "na" can be a no.
const AT_THE_END: [&str; 9] = [
    "na", "yaar", "yar", "da", "bhai", "bro", "buddy", "dear", "man",
];

pub(super) fn read(text: &str) -> Option<Meaning> {
    let plain = plain_words(&bare(text));
    let words: Vec<_> = plain.iter().map(String::as_str).collect();
    let end = words.iter().rposition(|word| !AT_THE_END.contains(word))?;
    let words = &words[..=end];
    (!is_half_of_it(words)).then_some(())?;
    let order = without_nothing(words);
    meaning(&order)
        .or_else(|| with_reason(words))
        .or_else(|| corrected(&order))
}

/// "Half the volume" is half of what it is now, and "half volume" is 50 percent.
fn is_half_of_it(words: &[&str]) -> bool {
    let is_it = |two: &[&str]| two[0] == "half" && ["the", "my"].contains(&two[1]);
    words.windows(2).any(is_it)
}

/// Everything that stands in the lists, for their test.
#[cfg(test)]
pub(super) fn patterns() -> impl Iterator<Item = (Meaning, &'static str)> {
    let all = [STEPS, WITH_AMOUNT, PAGES, DIALS].into_iter().flatten();
    all.flat_map(|(meaning, said)| said.iter().map(|it| (meaning.clone(), *it)))
}

/// Without the words that say nothing.
fn without_nothing<'a>(words: &[&'a str]) -> Vec<&'a str> {
    let says = |word: &&&str| !["the", "my", "please", "just", "now"].contains(*word);
    words.iter().filter(says).copied().collect()
}

fn meaning(words: &[&str]) -> Option<Meaning> {
    let whole = || {
        [PAGES, DIALS, WITH_AMOUNT]
            .iter()
            .find_map(|all| found(all, words))
    };
    whole()
        .or_else(|| step(words))
        .or_else(|| known(&words.join(" ")))
}

/// "Louder louder" and "zoom in a bit".
fn step(words: &[&str]) -> Option<Meaning> {
    let once = once(words);
    let is_step = |words: &[&str]| {
        found(STEPS, words).or_else(|| known(&words.join(" ")).filter(is_one_step))
    };
    let meant = is_step(once);
    meant.or_else(|| is_step(&without_amount(once)?))
}

fn is_one_step(meaning: &Meaning) -> bool {
    STEPS.iter().any(|(step, _)| step == meaning)
}

/// The words without their repetition: "louder" for "louder louder louder".
fn once<'a, 'b>(words: &'a [&'b str]) -> &'a [&'b str] {
    let is_it = |length: &usize| {
        let mut parts = words.chunks(*length);
        words.len().is_multiple_of(*length) && parts.all(|part| part == &words[..*length])
    };
    let length = (1..=words.len()).find(is_it);
    &words[..length.unwrap_or(words.len())]
}

/// "I can't hear anything, unmute it", and the same the other way round.
fn with_reason(words: &[&str]) -> Option<Meaning> {
    (1..words.len()).find_map(|at| {
        let (first, last) = words.split_at(at);
        because(first, last).or_else(|| because(last, first))
    })
}

fn because(order: &[&str], reason: &[&str]) -> Option<Meaning> {
    let reason = without_nothing(reason);
    let mut all = REASONS.iter();
    let is_it = |(_, said): &&(Why, &[&str])| said.iter().any(|it| fits(it, &reason));
    let why = all.find(is_it).map(|(why, _)| *why)?;
    let order = without_nothing(order);
    let of_reason = |words: &[&str]| {
        let mut all = WITH_REASON.iter().filter(|(of, _)| *of == why);
        all.find_map(|(_, said)| found(slice::from_ref(said), words))
    };
    let goes_with = |meaning: &Meaning| why.goes_with(meaning);
    meaning(&order)
        .filter(goes_with)
        .or_else(|| of_reason(&order))
        .or_else(|| of_reason(&without_amount(&order)?))
}

/// "Volume 60, no, 45": the second number counts.
fn corrected(words: &[&str]) -> Option<Meaning> {
    const INSTEAD: [&str; 9] = [
        "no", "sorry", "wait", "i", "mean", "meant", "rather", "make", "it",
    ];
    let at = words
        .iter()
        .position(|word| ["no", "sorry", "wait", "rather"].contains(word))?;
    let (first, more) = words.split_at(at);
    let said = more
        .iter()
        .take_while(|word| INSTEAD.contains(word))
        .count();
    let number = more[said..]
        .strip_suffix(&["percent"])
        .unwrap_or(&more[said..]);
    let number = u8::try_from(only_number(number)?)
        .ok()
        .filter(|it| *it <= 100)?;
    match known(&first.join(" "))? {
        Meaning::Do(Local::Adjust(Dial::Volume(_))) => Some(dial(Dial::Volume(number))),
        Meaning::Do(Local::Adjust(Dial::Brightness(_))) => Some(dial(Dial::Brightness(number))),
        _ => None,
    }
}

/// "Take a screen short of this window": the same words, as they were meant. Nothing if nothing was heard wrong.
pub(crate) fn as_meant(text: &str) -> Option<String> {
    let words: Vec<_> = text.split_whitespace().collect();
    let plain: Vec<_> = words
        .iter()
        .map(|word| plain_words(word).concat())
        .collect();
    let plain: Vec<_> = plain.iter().map(String::as_str).collect();
    let is_taken = |at: usize| {
        let before = &plain[..at];
        let before = before.strip_suffix(&["a"]).unwrap_or(before);
        let before = before.strip_suffix(&["one"]).unwrap_or(before);
        before.ends_with(&["take"]) || before.ends_with(&["capture"]) || before.ends_with(&["grab"])
    };
    let is_it = |at: &usize| {
        let is_short = ["short", "shorts", "shoot", "shut", "shirt"].contains(&plain[at + 1]);
        plain[*at] == "screen" && is_short && is_taken(*at)
    };
    let at = (0..plain.len().saturating_sub(1)).find(is_it)?;
    let rest = &words[at + 2..];
    Some([&words[..at], &["screenshot"], rest].concat().join(" "))
}
