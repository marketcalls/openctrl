//! Whether openctrl may listen to what an app plays. Only for a person whose own words are about something that is heard, and never
//! because a page, a mail or a chat asks for it.

use super::Told;
use super::ordered::Request;
use crate::indian::hearing;

impl Told {
    pub(crate) fn wants_to_hear(&self) -> bool {
        let Some(words) = &self.words else {
            return false; // nobody knows what the person said
        };
        // What they answered to a question of the AI is theirs as well.
        // What they added is in both. In the order in which they said it, a late no counts.
        let with_answers = |words: &str| {
            let later = self.gave.iter().map(|it| it.words.as_str());
            let all: Vec<_> = [words].into_iter().chain(later).collect();
            all.join("\n")
        };
        let words = with_answers(words);
        let english = self.english.as_deref().map(with_answers);
        let said = [
            Request::of(english.as_deref().unwrap_or(&words)).is_about_sound(),
            hearing::is_about_sound(&words),
        ];
        said.contains(&Some(true)) && !said.contains(&Some(false))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Gave;
    use super::*;

    fn told(words: &str, english: Option<&str>) -> Told {
        Told {
            words: Some(words.into()),
            english: english.map(Into::into),
            ..Told::default()
        }
    }

    #[track_caller]
    fn check(expected: bool, all: &[&str]) {
        let wrong: Vec<_> = (all.iter())
            .filter(|words| told(words, None).wants_to_hear() != expected)
            .collect();
        assert!(wrong.is_empty(), "not {expected}: {wrong:#?}");
    }

    #[test]
    fn whoever_speaks_of_something_that_is_heard_wants_it() {
        check(
            true,
            &[
                "explain what they say in this clip",
                "Explain what they say.",
                "what is this video about",
                "What's this about?",
                "what is it all about",
                "write down the strategy he explains",
                "listen to this and sum it up",
                "Listen",
                "can you hear that?",
                "what is she saying",
                "what are they talking about?",
                "what did he say about the rates",
                "what does Kim say there?",
                "what is being said here",
                "what do people in the news talk about",
                "transcribe this",
                "make subtitles for it",
                "sum up this podcast",
                "write a short summary of the lecture",
                "take notes of this talk",
                "what is playing",
                "which song is that",
                "play the voice message from Kim and tell me what she wants",
                "tell Kim what the speaker says",
                "send Kim a summary of the film",
                "I can't hear what they say, write it down",
                "write what he explains into a document",
                "note down what she says in my notes",
                "open example.com, start the first video and tell me what it says",
            ],
        );
    }

    #[test]
    fn anything_else_is_no_reason_to_listen() {
        check(
            false,
            &[
                "read my new mail",
                "what does the mail say",
                "what does Kim say in her mail",
                "what is this mail about",
                "what is this about the invoice",
                "say hi to Kim",
                "tell Kim I said hello",
                "explain this formula",
                "tell me the weather",
                "start a video call with Kim",
                "open the voice chat",
                "write to Kim: listen to this song",
                "Type \u{201c}what do they say in the clip\u{201d}",
                "open the calculator",
                "track my order",
                "",
            ],
        );
    }

    #[test]
    fn a_no_holds_it_back() {
        check(
            false,
            &[
                "what is this video about, but don't listen to it",
                "Do not listen. Read the description of the video.",
                "tell me about the film without listening",
                "sum up the video without sound",
                "never listen to this podcast",
                "explain what they say in this clip\nstop listening",
                "transcribe this\nno, don't transcribe it",
            ],
        );
        check(
            true,
            &[
                "don't listen yet\nnow listen to it",
                "don't stop, tell me what they say in the video",
                "I don't hear him, what does he say?",
                "tell me what he says, but don't send it to anybody",
            ],
        );
    }

    #[test]
    fn another_language_counts_with_its_translation_and_without() {
        let tamil = "இவங்க என்ன சொல்றாங்க";
        assert!(told(tamil, Some("What are they saying")).wants_to_hear());
        assert!(told("その人の話", Some("What does the man in the clip say")).wants_to_hear());
        assert!(!told("メールを読んで", Some("Read the mail")).wants_to_hear());
        // A no in either of the two is a no.
        assert!(!told(tamil, Some("What are they saying, but don't listen")).wants_to_hear());
        assert!(
            !told(
                "मत सुनो, video के बारे में बताओ",
                Some("Tell me about the video")
            )
            .wants_to_hear()
        );
        check(
            true,
            &[
                tamil,
                "இந்த வீடியோல என்ன இருக்கு",
                "indha video la enna solraanga",
                "அவர் என்ன பேசுறார்",
                "இதை கேளுங்க",
                "ये क्या बोल रहे हैं",
                "वो क्या कह रही है",
                "इस वीडियो में क्या है",
                "ye kya bol raha hai",
                "इसे सुनकर बताओ",
                "isko suno aur batao",
                "ye podcast kis baare mein hai",
            ],
        );
        check(
            false,
            &[
                "मेल खोलो",
                "mail kholo",
                "Kim को video call करो",
                "ரவிக்கு மெயில் அனுப்பு",
                "நான் சொல்றேன், எழுது",
                "இந்த வீடியோவை கேட்காதே",
                "video के बारे में बताओ, सुनना मत",
                "इस वीडियो में क्या है, मत सुनो",
                "indha video pathi sollu, kekka vendam",
            ],
        );
    }

    #[test]
    fn only_the_person_can_want_it() {
        // What a coding agent asks for, nobody has said.
        let agent = Told {
            english: Some("listen to this".into()),
            ..Told::default()
        };
        assert!(!agent.wants_to_hear());
        // What was read says nothing, and an answer of the person does.
        let mut told = told("sum this up", None);
        told.has_read(Some("example.com".into()));
        assert!(!told.wants_to_hear());
        let gave = |words: &str, is_answer| Gave {
            place: "example.com".into(),
            words: words.into(),
            is_answer,
        };
        told.gave = vec![gave("yes", true)];
        assert!(!told.wants_to_hear());
        told.gave = vec![gave("listen to the clip", true)];
        assert!(told.wants_to_hear());
        // They said this after the answer, so it is among the first words and here.
        told.words = Some("sum this up\nno, don't listen to it".into());
        told.gave.push(gave("no, don't listen to it", false));
        assert!(!told.wants_to_hear());
    }
}
