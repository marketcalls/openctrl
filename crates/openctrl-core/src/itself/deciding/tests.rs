//! Each sentence that counts, beside sentences that look like it and are an order, a question to the AI, or a text.

use super::source::JEV;
use super::*;
use crate::decisions::DecisionsFrom;
use crate::{App, Itself, Meaning, about_itself, meant};
use Deciding::{AiOnly, AiOnlyAsBefore, DecisionsFirst, SortFirst, Together};
use DecisionsFrom::{GeminiOverOpenRouter, JevOverOpenRouter, OpenAiOverOpenRouter};

fn said(words: &str) -> Option<AboutDeciding> {
    about_deciding(&words.into())
}

/// Each of these says this, also if it was spoken. And nothing else in openctrl takes it for its own before.
fn all_say(expected: AboutDeciding, all: &str) {
    let app = |name: &str| App {
        name: name.into(),
        path: format!("/Applications/{name}.app").into(),
    };
    let apps = ["Notes", "Mail", "Codex", "Calculator", "Keynote", "Music"].map(app);
    let mut others = vec![];
    for words in all.split('|').map(str::trim) {
        for wish in [words.into(), Wish::spoken(words, None)] {
            let about = about_itself(&wish, &[("Codex", 0), ("OpenAI", 1), ("Google Gemini", 2)]);
            let meaning = meant(&wish, &apps);
            if about != Some(Itself::Decide(expected)) || meaning != Meaning::Unknown {
                others.push(format!("{words}: {about:?}, {meaning:?}"));
            }
        }
    }
    assert!(others.is_empty(), "{expected:?}\n{}", others.join("\n"));
}

fn none_say_it(all: &str) {
    let wrong = all.split('|').map(str::trim).filter_map(|words| {
        let about = said(words).or_else(|| about_deciding(&Wish::spoken(words, None)))?;
        Some(format!("{words}: {about:?}"))
    });
    let wrong: Vec<_> = wrong.collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_five_ways_are_chosen_by_their_names() {
    for (way, all) in [
        (
            AiOnly,
            "use AI only|AI only|Use AI only.|please use AI only from now on|use only AI|use only the AI|switch to AI only|\
             go back to AI only|can you use AI only|use just the AI|use the AI alone|set the way you decide to AI only",
        ),
        (
            AiOnlyAsBefore,
            "AI only as before|AI only, as before|use AI only as before|use AI only, as before, please|switch to AI only like before|\
             use only AI as before",
        ),
        (
            DecisionsFirst,
            "decisions first|Decisions first!|use decisions first|decision first|take decisions first|switch to decisions first|\
             use AI and decisions|use AI + decisions|AI + Decisions|use AI with decisions|use the decisions|use a decision model",
        ),
        (
            Together,
            "AI and decisions together|use AI and decisions together|use AI and decisions at the same time|\
             use decisions and AI together",
        ),
        (
            SortFirst,
            "sort first|Sort first.|use sort first|switch to sort first|sort first from now on|use sort first mode",
        ),
    ] {
        all_say(AboutDeciding::Way(way), all);
    }
}

#[test]
fn a_sentence_that_says_more_is_an_order() {
    none_say_it(
        "go to decisions|select the decisions|take the decisions|choose the decision|sort first the mails from today|sort first by name|sort the first column|first sort the list|sort first and then print|\
         use AI only for this letter|use AI only for this|use AI|AI|only AI|the only AI that I know|write AI only|\
         is this AI only|AI only works online|as before|like before|make it as before|\
         decisions first then the minutes|which decisions first|write decisions first|first decisions|decisions|the decisions|\
         show me the decisions|AI and decisions|a talk about AI and decisions|read the page about AI and decisions|\
         AI and decisions together with Sam|together|don't use AI only|do not use decisions first|open decisions first|\
         type sort first|click sort first|search for AI only",
    );
}

#[test]
fn the_source_of_the_decisions_is_chosen_by_its_name() {
    let exactly = Source::Exactly;
    for (source, all) in [
        (
            Source::Gemini,
            "take the decisions from Gemini|get the decisions from Google|use Gemini for the decisions|\
             take the decisions from Google Gemini|ask Gemini for the decisions|let Gemini decide|\
             take your decisions from Gemini from now on",
        ),
        (
            Source::OpenAi,
            "take the decisions from OpenAI|take the decisions from Open AI|use OpenAI for decisions|let OpenAI decide",
        ),
        (
            exactly(JevOverOpenRouter),
            "take the decisions from Jev|Take the decisions from Jev.|take decisions from Jev|use Jev for the decisions|let Jev decide|\
             take the decisions from Jev over OpenRouter",
        ),
        (
            exactly(GeminiOverOpenRouter),
            "take the decisions from Gemini over OpenRouter|take the decisions from OpenRouter|\
             take the decisions from Gemini through open router",
        ),
        (
            exactly(OpenAiOverOpenRouter),
            "take the decisions from OpenAI over OpenRouter|use OpenAI via OpenRouter for the decisions",
        ),
        (
            Source::Any,
            "take the decisions from any of them|take the decisions from whatever is there|take the decisions from whoever has a key",
        ),
    ] {
        all_say(AboutDeciding::From(source), all);
    }
    none_say_it(
        "take the decisions from the board|take the decisions from Gemini and OpenAI|take the decisions from the mail|\
         use Gemini|use OpenAI|take the picture from Gemini|let Sam decide|let me decide|let her decide|\
         take the decisions from Jev into the notes|take the decisions from Codex over OpenRouter|\
         take the decisions from Gemini over OpenAI|get the decisions|decisions from Jev|write the decisions from Jev",
    );
}

/// Nobody who listens for a living knows this name. Typed, and in any other sentence, it is a person.
#[test]
fn jev_is_understood_when_it_was_heard_as_a_first_name() {
    let jev = Some(AboutDeciding::From(JEV));
    for words in [
        "Take the decisions from Jeff.",
        "use Jeff for the decisions",
    ] {
        assert_eq!(about_deciding(&Wish::spoken(words, None)), jev, "{words}");
        assert_eq!(said(words), None, "{words}");
    }
    assert_eq!(about_deciding(&Wish::spoken("let Jeff decide", None)), None);
}

#[test]
fn openctrl_says_which_way_it_uses() {
    all_say(
        AboutDeciding::Which,
        "which way do you decide|Which way do you decide?|how do you decide|what are you using|What are you using?|\
         what are you using now|who decides|which way are you using|where do the decisions come from|\
         where do you get the decisions from",
    );
    none_say_it(
        "what are you using for it|what are you using to write this|what is Sam using|which way is it to the station|\
         which way do I decide|how do you decide what to buy|how do I decide|what do you use|who decides about the budget|\
         which way|what are they using|where do the decisions in this letter come from",
    );
}

#[test]
fn a_key_that_was_copied_can_be_used_without_a_keyboard() {
    for (company, all) in [
        (
            None,
            "use the key I copied|Use the key I copied.|use the key that I copied|use the key I've copied|use the key I have copied|\
             use the key I just copied|use my copied key|use the copied key|take the key I copied|keep the key I copied|\
             use the key from the clipboard|use the key on my clipboard|use the key I copied for the decisions|\
             use the key that's on the clipboard",
        ),
        (
            Some(KeyOf::OpenAi),
            "use the key I copied for OpenAI|use the OpenAI key I copied|use the OpenAI key that I copied",
        ),
        (
            Some(KeyOf::Google),
            "use the key I copied for Google|use the key I copied for Gemini|use my Google key that I copied",
        ),
        (
            Some(KeyOf::OpenRouter),
            "use the key I copied for OpenRouter|use the open router key I copied|use the key I copied for Jev",
        ),
    ] {
        all_say(AboutDeciding::CopiedKey(company), all);
    }
    none_say_it(
        "use the key I copied to open the page|use the key|use the key I copied for the door|type the key I copied|\
         paste the key I copied|what is the key I copied|use the key I copied in the form|use the text I copied|\
         use the enter key|press the key I copied|copy the key|I copied the key|send the key I copied to Sam|\
         use the house key I copied|use the key I copied for OpenAI in the form",
    );
}

#[test]
fn a_key_is_forgotten_only_by_its_company() {
    all_say(
        AboutDeciding::ForgetKey(KeyOf::Google),
        "forget my Google key|forget the Google key|forget the key for Gemini|forget the key of Google",
    );
    all_say(
        AboutDeciding::ForgetKey(KeyOf::OpenRouter),
        "forget my OpenRouter key",
    );
    none_say_it(
        "forget my key|forget the key|forget my house key|delete my Google key|forget it|don't forget my Google key",
    );
}

/// In the letters of the language, in Latin ones, and mixed. Nobody who speaks these has checked them yet.
#[test]
fn the_ways_are_chosen_in_indian_languages_too() {
    for (way, all) in [
        (
            AiOnly,
            "AI only use करो|AI only use karo|सिर्फ AI use करो|सिर्फ़ एआई इस्तेमाल करो|sirf AI use karo|केवल AI|अब से सिर्फ AI use करो|\
             फक्त AI वापरा|fakt AI use kara|AI only use pannu|AI மட்டும் use பண்ணு|ஏஐ மட்டும் பயன்படுத்து|AI mattum use pannu|\
             இனிமேல் AI மட்டும் use பண்ணு|AI మాత్రమే use చెయ్|ఏఐ మాత్రమే వాడు|AI matrame use chey|AI ಮಾತ್ರ use ಮಾಡು|ಎಐ ಮಾತ್ರ ಬಳಸು|\
             AI matra use madu|AI മാത്രം use ചെയ്യൂ|എഐ മാത്രം ഉപയോഗിക്കൂ|শুধু AI use করো|শুধু এআই ব্যবহার করো|shudhu AI use koro|\
             ફક્ત AI use કરો|ફક્ત એઆઈ વાપરો|ਸਿਰਫ਼ AI use ਕਰੋ|ਸਿਰਫ਼ ਏਆਈ ਵਰਤੋ",
        ),
        (
            AiOnlyAsBefore,
            "पहले जैसा सिर्फ AI use करो|sirf AI pehle jaisa use karo|AI only as before use karo|आधीसारखं फक्त AI वापरा|\
             முன்ன மாதிரி AI மட்டும் use பண்ணு|AI mattum munna maadhiri use pannu|ముందులాగే AI మాత్రమే use చెయ్|\
             ಮೊದಲಿನಂತೆ AI ಮಾತ್ರ use ಮಾಡು|പഴയതുപോലെ AI മാത്രം use ചെയ്യൂ|আগের মতো শুধু AI use করো|પહેલા જેવું ફક્ત AI use કરો|\
             ਪਹਿਲਾਂ ਵਾਂਗ ਸਿਰਫ਼ AI use ਕਰੋ",
        ),
        (
            DecisionsFirst,
            "decisions first use करो|decisions first karo|पहले decisions लो|pehle decisions lo|decisions पहले लो|पहले फ़ैसले लो|\
             AI और decisions use करो|AI aur decisions use karo|आधी decisions घ्या|decisions first use pannu|முதல்ல decisions எடு|\
             decisions முதலில் use பண்ணு|AI-யும் decisions-உம் use பண்ணு|AI um decisions um use pannu|ముందు decisions తీసుకో|\
             AI మరియు decisions use చెయ్|ಮೊದಲು decisions ತಗೋ|AI ಮತ್ತು decisions use ಮಾಡು|ആദ്യം decisions എടുക്കൂ|আগে decisions নাও|\
             AI আর decisions use করো|પહેલા decisions લો|AI અને decisions use કરો|ਪਹਿਲਾਂ decisions ਲਓ|AI ਅਤੇ decisions use ਕਰੋ",
        ),
        (
            Together,
            "AI और decisions साथ में use करो|AI aur decisions ek saath use karo|AI आणि decisions एकत्र वापरा|\
             AI-யும் decisions-உம் சேர்த்து use பண்ணு|AI um decisions um onna use pannu|AI and decisions together use pannu|\
             AI మరియు decisions కలిపి use చెయ్|AI ಮತ್ತು decisions ಒಟ್ಟಿಗೆ use ಮಾಡು|AI-യും decisions-ഉം ഒരുമിച്ച് use ചെയ്യൂ|\
             AI আর decisions একসাথে use করো|AI અને decisions સાથે use કરો|AI ਅਤੇ decisions ਇਕੱਠੇ use ਕਰੋ",
        ),
        (
            SortFirst,
            "sort first use करो|sort first use karo|sort first use pannu|sort first use பண்ணு|sort first use చెయ్|sort first use ಮಾಡು|\
             sort first use ചെയ്യൂ|sort first use করো|sort first use કરો|sort first use ਕਰੋ",
        ),
    ] {
        all_say(AboutDeciding::Way(way), all);
    }
}

#[test]
fn everything_else_is_said_in_indian_languages_too() {
    for (about, all) in [
        (
            AboutDeciding::From(JEV),
            "Jev से decisions लो|Jev se decisions lo|decisions Jev से लो|Jev कडून decisions घ्या|Jev-ல இருந்து decisions எடு|\
             Jev kitta irundhu decisions edu|Jev నుండి decisions తీసుకో|Jev ಇಂದ decisions ತಗೋ|Jev-ൽ നിന്ന് decisions എടുക്കൂ|\
             Jev থেকে decisions নাও|Jev પાસેથી decisions લો|Jev ਤੋਂ decisions ਲਓ",
        ),
        (
            AboutDeciding::From(Source::Gemini),
            "Gemini से decisions लो|फ़ैसले जेमिनी से लो|கூகுள்ல இருந்து decisions எடு|Gemini nundi decisions teesuko",
        ),
        (
            AboutDeciding::From(Source::OpenAi),
            "OpenAI से decisions लो|open ai se decisions lo|OpenAI থেকে decisions নাও",
        ),
        (
            AboutDeciding::Which,
            "तुम कैसे decide करते हो|tum kaise decide karte ho|आप कैसे फ़ैसला करते हैं|तुम क्या use कर रहे हो|aap kya use kar rahe ho|\
             நீ எப்படி decide பண்ற|neenga eppadi decide panreenga|நீ என்ன use பண்ற|nee enna use panra|నువ్వు ఎలా decide చేస్తున్నావు|\
             మీరు ఏమి use చేస్తున్నారు|ನೀನು ಹೇಗೆ decide ಮಾಡ್ತೀಯ|നീ എങ്ങനെ decide ചെയ്യുന്നു|তুমি কীভাবে decide করছ|তুমি কী use করছ|\
             તમે કેવી રીતે decide કરો છો|ਤੁਸੀਂ ਕਿਵੇਂ decide ਕਰਦੇ ਹੋ",
        ),
        (
            AboutDeciding::CopiedKey(None),
            "मैंने जो key copy की है वो use करो|maine jo key copy ki hai wo use karo|जो key मैंने copy की है उसे use करो|copied key use karo|\
             मी copy केलेली key वापरा|நான் copy பண்ண key use பண்ணு|naan copy panna key use pannu|నేను copy చేసిన key use చెయ్|\
             ನಾನು copy ಮಾಡಿದ key use ಮಾಡು|ഞാൻ copy ചെയ്ത key use ചെയ്യൂ|আমি যে key copy করেছি সেটা use করো|મેં copy કરેલી key use કરો|\
             ਮੈਂ copy ਕੀਤੀ key use ਕਰੋ",
        ),
        (
            AboutDeciding::CopiedKey(Some(KeyOf::OpenAi)),
            "maine jo OpenAI key copy ki hai wo use karo|naan copy panna OpenAI key use pannu",
        ),
        (
            AboutDeciding::ForgetKey(KeyOf::Google),
            "Google key भूल जाओ|meri Google key bhool jao|என் Google key மறந்துடு",
        ),
    ] {
        all_say(about, all);
    }
}

#[test]
fn an_order_in_an_indian_language_stays_one() {
    none_say_it(
        "पहले sort करो|आज के mails पहले sort करो|pehle sort karo|सिर्फ AI वाले mails दिखाओ|sirf ye use karo|AI use करो|\
         पहले फैसला करो|पहले decisions पढ़ो|Jev से बात करो|Jev se paisa lo|Gemini use karo|Sam से decisions लो|\
         वो कैसे decide करता है|वो क्या use करता है|यह क्या है|மட்டும்|AI மட்டும் தேடு|முதல்ல sort பண்ணு|நான் copy பண்ண text use பண்ணு|\
         key copy करो|मैंने key copy की है|key use करो|शुरू में decisions लिखो|AI మాత్రమే వద్దు|সিদ্ধান্ত|শুধু AI না",
    );
}

/// The words of a translation count like English ones.
#[test]
fn a_translation_says_it_as_well() {
    let wish = Wish::spoken("ഇനി എഐ മാത്രം മതി", Some("Use AI only from now on."));
    assert_eq!(about_deciding(&wish), Some(AboutDeciding::Way(AiOnly)));
}

/// Most people name the model, and only one of the two ways to it has a key.
#[test]
fn a_model_is_asked_where_there_is_a_key() {
    use KeyOf::{Google, OpenAi as AtOpenAi, OpenRouter};
    for (source, keys, expected) in [
        (Source::Gemini, &[][..], Some(DecisionsFrom::Gemini)),
        (Source::Gemini, &[OpenRouter], Some(GeminiOverOpenRouter)),
        (
            Source::Gemini,
            &[OpenRouter, Google],
            Some(DecisionsFrom::Gemini),
        ),
        (Source::OpenAi, &[Google], Some(DecisionsFrom::OpenAi)),
        (
            Source::OpenAi,
            &[AtOpenAi, OpenRouter],
            Some(DecisionsFrom::OpenAi),
        ),
        (Source::OpenAi, &[OpenRouter], Some(OpenAiOverOpenRouter)),
        (JEV, &[Google], Some(JevOverOpenRouter)),
        (Source::Any, &[Google], None),
    ] {
        assert_eq!(source.with(keys), expected, "{source:?} {keys:?}");
    }
}
