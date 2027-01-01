//! What a sentence is about that is no order. What has to be thought about goes to an AI, and what has nothing to do with the
//! video to the rest of openctrl.

use crate::editor::said::about::tells_somebody;
use crate::editor::said::phrase::Phrase;

/// Somebody else is asked for this, something else is, or it is a question, and those get an answer.
const ELSEWHERE: &str = "send|mail|email|message|text|call|phone|ring|open|search|look up|write|type|tell|ask|remind|book|buy|\
    order|pay|what|whats|who|whos|when|where|why|how|which|is|are|do|does|did|was|were|will|should|may|thanks|thank you|good|\
    hello|hi|yes|no|record|find|click|press|tap|scroll|answer|reply|create|set an|set a|switch to|share|upload|download|install|\
    schedule|translate|dictate|read|start a|have you|has|can i|could i|calculate|log|sign|print|close the|new tab|next page";
/// Things that lie in other windows, and no video is made of them.
const OTHER_THINGS: &str = "password|wallpaper|folder|folders|document|documents|mail|mails|email|emails|message|messages|tab|\
    tabs|browser|calendar|meeting|appointment|song|playlist|alarm|timer|weather|news|contact|contacts|inbox|website|wifi|\
    bluetooth|reminder|flight|ticket|chat";
/// What a video has, and how people speak about cutting one.
const VIDEO_WORDS: &str = "video|recording|film|clip|cut|cuts|trim|second|seconds|minute|minutes|marker|markers|mark|marks|camera|\
    webcam|pointer|cursor|clicks|gif|mp4|voice|microphone|sound|sounds|audio|noise|silence|silent|pauses|breaks|gaps|beginning|\
    intro|outro|scene|scenes|shorter|longer|louder|quieter|slower|faster|frame|timeline|part|parts|volume|mute|transition|\
    subtitles|music|face|mistakes|repetitions";
/// Said about nothing in particular, they are about what one is working on.
const VERBS: &str = "cut|cut out|trim|hide|blur|cover|black out|mute|unmute|shorten|split|crop|clean up|clean|tidy up|improve|\
    tighten|speed up|slow down|zoom|remove|delete|keep|merge|fade|rotate|hide";

/// Whether an AI that only knows the orders for a video can do something with it.
pub(super) fn is_about_the_video(mut p: Phrase) -> bool {
    p.skip("can you|could you|would you|please|i want you to|i want to|lets");
    let has_time = p
        .rest()
        .iter()
        .any(|word| word.plain.starts_with('\u{231a}'));
    if p.begins(ELSEWHERE) || p.contains(OTHER_THINGS) || tells_somebody(p.from(p.at + 1)) {
        return false;
    }
    p.begins(VERBS) || has_time || p.contains(VIDEO_WORDS)
}
