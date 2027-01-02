//! What the AI hears about a step, and the few words of a question to the person.

pub(super) const WHY: usize = 500;

pub(super) const ONLY_THE_PICTURE: &str = "done. The list of controls shows no change, but the picture does. Look at it before you do this \
    again.";
/// An AI that makes a heading bold and then goes on with the text would write over the heading.
pub(super) const IS_SELECTED: &str = "done. The list of controls does not show what is selected. A text that you type now takes its place.";
pub(super) const ASKS_FIRST: &str =
    "not closed yet, because it asks something first. The question is on the screen now.";
pub(in crate::task) const ADDED: &str =
    "not done, because the person has just added something. Read it first.";
pub(in crate::task) const LATE: &str =
    "not done yet, because this call has taken too long. Go on with this step in a new call.";
/// Some apps for drawings and films have a clipboard of their own, so this is no step that did not work.
pub(in crate::task) const NOTHING_COPIED: &str = "done, but nothing new came onto the clipboard of the system. What was copied before is still on it, \
    so do not paste that. Select it first and copy again.";
pub(in crate::task) const NOTHING_AFTER: &str = "Nothing after that step was carried out.";
pub(in crate::task) const RAN_BEFORE: &str =
    "not done again, because it already ran before this reply.";
pub(super) const REFUSED: &str = "not done. The person said no. Do not try it again, also not in another way. Go on with the rest, if there \
    is any that does not need it.";
pub(super) const REFUSED_BEFORE: &str = "not done. The person has already said no to this, or did not answer, so they were not asked again. Leave it \
    out, and go on with the rest or end the task.";
pub(super) const NOT_ANSWERED: &str = "not done. Nobody answered the question of openctrl in time, and that is no yes. The person may be away. \
    Do not try to reach it in another way. Go on with the rest, if there is any that does not need it.";
pub(super) const IN_PART: &str = "Part of it may have run, so look at what is there now.";
pub(super) const INTERRUPTED: &str = "openctrl was told to wait, or the computer was locked, while it ran, so it may have run in part. Look at \
    what is there now.";
pub(super) const UNCLEAR: &str = "nobody can tell whether it worked.";
pub(super) const UNCLEAR_PART: &str = "it ended after the first part, because nobody can see whether it arrives. Look at what is there, and \
    if you cannot see it either, do not write the beginning again.";
pub(super) const AGAIN_IF_IT_FAILED: &str =
    "Look at the screen, and do it again only if it shows that it did not work.";
pub(super) const OUT_OF_REACH: &str = "This app or site is out of reach for openctrl.";
pub(super) const CHANGED: &str =
    "It changed while the person was asked, so their yes does not count for it any more.";
pub(super) const NO_QUESTION: &str =
    "The person had to allow this before, and now there is nothing to ask them.";
/// The AI has seen something private on the screen and wants to type it elsewhere.
pub const NOT_FILLED: &str = "Nothing was typed. openctrl fills in a private value only if the person gave it, and only if its \
    word is written exactly as you got it. If only the screen showed it, do the rest first, and then ask the person for it.";

pub(super) const NO_TEXT_BUT_LOOK: &str = "done, but it has no text. Use look to see what it shows, such as a chart. If the app also has it \
    as text or as a table, that is more exact.";
pub(super) const NO_TEXT: &str =
    "done, but it has no text. If the app also has it as text or as a table, open that.";
pub(super) const NOT_ALL: &str = "This is not all of it. Something can be missing above and below. Scroll until the last line that you got \
    is at the top, read again, and give no total before you have all.";
pub(super) const ONLY_THE_START: &str = "This is not all of it. Only the beginning can be read, wherever the view is. Say so, and give no \
    total.";
pub(super) const CELL_DIFFERS: &str = "Go on if that means the same. If not, the sheet read it as something else, such as a date. Write it \
    the way this sheet wants it, or with ' in front if it has to stay as it is.";
pub(super) const DIFFERS: &str =
    "Go on if that means the same. If not, see what the field wants, and write it that way.";
pub(super) const LOSES_LINES: &str = "The text there has several lines. With this step it would lose its lines, because the list shows it in \
    one. read_text gives them. Write it with its lines, or replace only the words that have to change. If it is meant to have \
    fewer lines, send the same step once more.";
pub(super) const WITH_GAPS: &str = "done, but the field did not take all of it. Send the same step once more, and openctrl writes it without \
    spaces.";
pub(super) const CUT: &str =
    "done, but the field did not take all of it. Tell the person which field it is.";
pub(super) const STILL_LOADING: &str =
    "After the last step the screen was still changing, so you have not seen yet what came of it.";
pub(super) const WHOSE_CHAT: &str = "not done, and nothing was typed. The step that was to open it changed nothing, or the screen is still \
    changing. Look first whose chat this is.";
pub(super) const HOLDS: &str = "The field already holds";
pub(super) const TO_REPLACE: &str =
    "If that is a draft that is not wanted there, replace it with set_value.";
pub(super) const NOBODY_THERE: &str = "To does not show the name that you wrote. Look who gets it, and send it only if that is who is meant.";
pub(super) const IF_MEANT: &str =
    "Send it only if that is who is meant. Otherwise put the right one there first.";
pub(super) const NOT_SEEN_YET: &str =
    "The last step opened another page or window that you have not seen.";
pub(super) const ASKS_NOW: &str = "After the last step the page asks something that you have not seen, so it may not be done yet.";
pub(super) const FORM_STAYS: &str = "After the last step the form is still there, with what you wrote into it. It may have been refused, \
    so look for a message about that.";
