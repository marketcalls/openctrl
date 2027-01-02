//! Everyday words came last of all commands. Nothing that had a meaning before them has another one now.

use super::beside_pictures::{WITH_SENTENCES, apps, sentences};
use super::*;

/// What people say about pictures and videos, in which many words of this list occur as well.
const MORE: [&str; 9] = [
    include_str!("../taking/read/tests.rs"),
    include_str!("../album/said.rs"),
    include_str!("../album/tests.rs"),
    include_str!("../preset.rs"),
    include_str!("../indian/taking.rs"),
    include_str!("../film/said/tests/starting.rs"),
    include_str!("../film/said/tests/odd.rs"),
    include_str!("../film/said/tests/indian.rs"),
    include_str!("../short.rs"),
];

#[test]
fn every_command_from_before_means_the_same() {
    let apps = apps();
    let (mut known, mut new) = (0, Vec::new());
    for sentence in WITH_SENTENCES.into_iter().chain(MORE).flat_map(sentences) {
        let before = without_everyday(&sentence, &apps);
        let now = understand(&sentence, &apps);
        if before != Meaning::Unknown {
            known += 1;
            assert_eq!(now, before, "{sentence}");
        // A name in braces stands for something else.
        } else if now != Meaning::Unknown && !new.contains(&sentence) && !sentence.contains('{') {
            new.push(sentence);
        }
    }
    assert!(known > 1_500, "only {known} sentences were found");
    // These were sentences for the AI in the tests of the others. Read each new one before it comes here.
    new.sort();
    assert_eq!(new, NOW_KNOWN);
}

/// What the tests of the others say as well, and what is known only now.
const NOW_KNOWN: [&str; 18] = [
    "Music நிறுத்து",
    "Resume the music",
    "Stop the music.",
    "close this",
    "make the video full screen",
    "page बड़ा करो",
    "stop the music",
    // While something is recorded, these three end that, and nobody asks here.
    "stop the video",
    "undo karo na",
    "undo करो",
    "what is 18 percent of 2450",
    "zoom in a bit",
    "आवाज़ ज़रा कम कर दो",
    "आवाज़ बंद करो",
    "गाना बंद करो",
    "वीडियो रोको",
    "மியூசிக்கை நிறுத்து.",
    "வீடியோவை நிறுத்து",
];
