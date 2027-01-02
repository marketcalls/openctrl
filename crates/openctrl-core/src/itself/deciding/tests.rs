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
    let apps = ["Notes", "Mail", "Codex", "Calculator", "Key Notes", "Music"].map(app);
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
             go back to AI only|can you use AI only|use just the AI|use the AI alone|set the way you decide to AI only|only use AI|\
             just use AI|only use the AI|just use my AI|use my AI only|use the AI only|let the AI decide|let my AI decide everything|\
             only the AI decides|use A.I. only|A.I. only|use A I only|back to AI only|no, use AI only|no, AI only|actually, use AI only|\
             I'd like AI only",
        ),
        (
            AiOnlyAsBefore,
            "AI only as before|AI only, as before|use AI only as before|use AI only, as before, please|switch to AI only like before|\
             use only AI as before",
        ),
        (
            DecisionsFirst,
            "decisions first|Decisions first!|use decisions first|decision first|take decisions first|switch to decisions first|\
             use AI and decisions|use AI + decisions|AI + Decisions|AI plus decisions|use AI plus decisions|use AI with decisions|use the decisions|use a decision model|\
             I'd like decisions first|I would like decisions first|no, use decisions first|actually, decisions first",
        ),
        (
            Together,
            "AI and decisions together|use AI and decisions together|use AI and decisions at the same time|\
             use decisions and AI together|AI + decisions together|use AI + decisions together",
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
         show me the decisions|AI and decisions|a talk about AI and decisions|a talk about AI plus decisions|read the page about AI and decisions|\
         AI and decisions together with Sam|together|don't use AI only|open decisions first|\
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

/// Nobody who listens for a living knows this name. Typed, and in any other sentence, it is a person. Whether a person is meant here,
/// too, depends on what is set.
#[test]
fn jev_can_be_meant_when_it_was_heard_as_a_first_name() {
    let heard = |words: &str| about_deciding(&Wish::spoken(words, None));
    let perhaps = Some(AboutDeciding::From(Source::HeardAsJev));
    for words in [
        "Take the decisions from Jeff.",
        "use Jeff for the decisions",
        "Jeff से decisions लो",
        "Jeff kitta irundhu decisions edu",
    ] {
        assert_eq!(heard(words), perhaps, "{words}");
        assert_eq!(said(words), None, "{words}");
    }
    let surely = Some(AboutDeciding::From(JEV));
    let words = "take the decisions from Jeff over OpenRouter";
    assert_eq!(heard(words), surely);
    for words in [
        "let Jeff decide",
        "Get the decisions from Jeff.",
        "fetch the decisions from Jeff",
        "ask Jeff for the decisions",
    ] {
        assert_eq!(heard(words), None, "{words}");
    }
}

/// A name that only sounds like one of them belongs to somebody else. Openctrl would take the decisions from there, and it costs.
#[test]
fn a_name_that_sounds_like_a_source_is_none() {
    none_say_it(
        "take the decisions from Germany|take the decisions from Jemima|take the decisions from Jaimini|take the decisions from OpenAir|\
         take the decisions from Gemma|use Goggles for the decisions|take the decisions from Jenny|take the decisions from Jen|\
         let Jemima decide|use the OpenAir key I copied|forget my Google Play key",
    );
}

#[test]
fn a_way_and_its_source_are_chosen_in_one_sentence() {
    for (way, source, all) in [
        (
            DecisionsFirst,
            Source::Gemini,
            "use decisions first with Gemini|decisions first with Google|decisions first from Gemini|use decisions first with the decisions from Gemini|\
             decide with Gemini",
        ),
        (
            SortFirst,
            JEV,
            "use sort first with Jev|sort first with Jev",
        ),
        (
            Together,
            Source::OpenAi,
            "use AI and decisions together with OpenAI",
        ),
    ] {
        all_say(AboutDeciding::WayFrom(way, source), all);
    }
    none_say_it(
        "AI only with Gemini|use AI only with OpenAI|decisions first with Sam|sort first with the names|decide with Sam",
    );
}

/// Or only the window could do that.
#[test]
fn the_decisions_are_switched_off_and_on() {
    all_say(
        AboutDeciding::Way(AiOnly),
        "turn off the decisions|Turn the decisions off.|switch off decisions|switch the decisions off|stop using the decisions|\
         stop using decisions|don't use the decisions|do not use decisions|use no decisions|no decisions|turn off decisions first|\
         stop using decisions first|don't use decisions first|disable the decisions|turn off AI and decisions|switch off sort first|\
         without decisions|stop using the decision model|turn off the decision model",
    );
    all_say(
        AboutDeciding::Way(AiOnly),
        "decisions बंद करो|decisions band karo|decisions off karo|decisions use मत करो|decisions off பண்ணு|decisions வேண்டாம்|\
         decisions vendam|decisions நிறுத்து|decisions ఆపు|decisions వద్దు|decisions ಬೇಡ|decisions വേണ്ട|decisions বন্ধ করো|\
         decisions બંધ કરો|decisions ਬੰਦ ਕਰੋ|decisions बंद करा",
    );
    all_say(
        AboutDeciding::Way(DecisionsFirst),
        "turn on the decisions|turn the decisions on|switch on decisions|enable the decisions|switch to decisions|use decisions|\
         switch on decisions first|decisions on karo|decisions चालू करो|decisions on பண்ணு",
    );
    all_say(AboutDeciding::Way(SortFirst), "turn on sort first");
    none_say_it(
        "turn off the light|stop the decisions|don't use AI only|turn off AI only|turn off the AI|no|turn off|stop using it|\
         turn off the decisions in the minutes|don't decide|turn on the wifi|no decisions were made|without decisions nothing works",
    );
}

/// These are words for what is on the screen, too. If nothing there has such a name, the way is meant.
#[test]
fn a_way_is_picked_with_the_words_for_a_list() {
    for (words, way) in [
        ("choose decisions first", DecisionsFirst),
        ("pick AI only", AiOnly),
        ("select AI and decisions together", Together),
        ("choose sort first", SortFirst),
        ("pick AI only as before", AiOnlyAsBefore),
    ] {
        assert_eq!(said(words), Some(AboutDeciding::Way(way)), "{words}");
        let meaning = meant(&words.into(), &[]);
        assert!(matches!(meaning, Meaning::Touch(_)), "{words}: {meaning:?}");
    }
}

/// While a task runs, behind a question of the AI, and behind a text that was just typed, most of these belong to that.
#[test]
fn only_a_whole_name_behind_a_clear_verb_is_said_to_openctrl_for_sure() {
    let is_clear = |words: &str| {
        let wish = Wish::spoken(words, None);
        about_deciding(&wish).is_some() && can_only_be_about_deciding(&wish)
    };
    for words in "use AI only|use AI only from now on|please use decisions first|switch to sort first|go back to AI only|\
                  use AI and decisions together|use AI only, as before|switch back to AI only|use the key I copied|use the Google key I copied|\
                  take the decisions from Gemini|what are you using|which way do you decide|AI only use करो|decisions first use பண்ணு|\
                  forget my Google key|turn off the decisions|use decisions first with Gemini|can you use AI only"
        .split('|')
    {
        assert!(is_clear(words.trim()), "{words}");
    }
    for words in "AI only|decisions first|sort first|and sort first|then sort first|and use sort first|just use the decisions|use the decisions|\
                  and take the decisions first|take the decisions first|and use the key I copied|then use the key I copied|the key I copied|\
                  AI decisions|only AI|use AI and decisions|and use AI only|no decisions|let Gemini decide|ask Gemini for the decisions|\
                  let the AI decide|use decisions|who decides|just use AI|I copied the key|decisions first with Gemini"
        .split('|')
    {
        assert!(!is_clear(words.trim()), "{words}");
    }
}

#[test]
fn openctrl_says_which_way_it_uses() {
    all_say(
        AboutDeciding::Which,
        "which way do you decide|Which way do you decide?|how do you decide|what are you using|What are you using?|\
         what are you using now|who decides|which way are you using|where do the decisions come from|\
         where do you get the decisions from|where do you get the decisions|where do you take your decisions",
    );
    none_say_it(
        "where do you get the decisions in this letter from|what are you using for it|what are you using to write this|what is Sam using|which way is it to the station|\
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
             use the key that's on the clipboard|use the API key I copied|use my API key that I copied|use the A.P.I. key I copied|\
             save the key I copied|store the key I copied|remember the key I copied|add the key I copied|use the key that I've just copied|\
             use the key I've just copied|I copied the key|I have copied the key|I've just copied the key|the key I copied|\
             use the copied API key|here is the key I copied|I copied a key",
        ),
        (
            Some(KeyOf::OpenAi),
            "use the key I copied for OpenAI|use the OpenAI key I copied|use the OpenAI key that I copied|use the OpenAI API key I copied|\
             save the OpenAI key I copied|the OpenAI key I copied|use the key I copied from OpenAI",
        ),
        (
            Some(KeyOf::Google),
            "use the key I copied for Google|use the key I copied for Gemini|use my Google key that I copied|the key I copied from Google|\
             I copied my Google key|I've copied the Google API key|add the Google key I copied",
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
         use the enter key|press the key I copied|copy the key|send the key I copied to Sam|I copied the key to the door|\
         I copied the text|I copied the key into the mail|the key I copied is wrong|use the key I copied from the page|\
         use the house key I copied|use the key I copied for OpenAI in the form",
    );
}

#[test]
fn a_key_is_forgotten_only_by_its_company() {
    all_say(
        AboutDeciding::ForgetKey(KeyOf::Google),
        "forget my Google key|forget the Google key|forget the key for Gemini|forget the key of Google|forget my Google API key|\
         remove my Google key|throw away my Google key|forget my API key for Google",
    );
    all_say(
        AboutDeciding::ForgetKey(KeyOf::OpenRouter),
        "forget my OpenRouter key",
    );
    none_say_it(
        "forget my key|forget the key|forget my house key|forget it|don't forget my Google key|remove my key|remove the key from Sam",
    );
}

/// Whoever asks openctrl to add one has to know how.
#[test]
fn whoever_wants_to_add_a_key_is_told_how() {
    for (whose, all) in [
        (
            Some(KeyOf::Google),
            "add my Google key|add a Google key|enter my Google API key|use my Google key|I have a Google key|set up my Google key",
        ),
        (Some(KeyOf::OpenRouter), "add an OpenRouter key"),
        (
            None,
            "add a key|add an API key|add my API key|how do I add a key|how can I add my key|how do I add an API key",
        ),
    ] {
        all_say(AboutDeciding::AddKey(whose), all);
    }
    none_say_it(
        "add a house key|add the key to the list|use my key|I have a key|add a key to the keyboard|how do I add a key to my car",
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
             ફક્ત AI use કરો|ફક્ત એઆઈ વાપરો|ਸਿਰਫ਼ AI use ਕਰੋ|ਸਿਰਫ਼ ਏਆਈ ਵਰਤੋ|सिर्फ AI का इस्तेमाल करो|sirf AI ka use karo|\
             केवल AI का उपयोग करो|AI மட்டும் போதும்|AI mattum podhum|AI మాత్రమే చాలు|ಎಐ ಮಾತ್ರ ಸಾಕು|AI മാത്രം മതി",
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
            "decisions first use करो|decisions first karo|पहले decisions लो|pehle decisions lo|decisions पहले लो|\
             decisions first का use करो|decisions first का इस्तेमाल करो|decisions first ka istemal karo|\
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
            "मैंने जो key copy की है उसका use करो|मैंने जो key copy की है उसका इस्तेमाल करो|मैंने जो API key copy की है वो use करो|\
             maine jo key copy ki hai uska use karo|நான் copy பண்ண API key use பண்ணு|मी copy केलेली API key वापरा|मैंने जो key copy की है वो use करो|maine jo key copy ki hai wo use karo|जो key मैंने copy की है उसे use करो|copied key use karo|\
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
            "Google key भूल जाओ|meri Google key bhool jao|என் Google key மறந்துடு|meri Google API key bhool jao",
        ),
    ] {
        all_say(about, all);
    }
}

#[test]
fn an_order_in_an_indian_language_stays_one() {
    none_say_it(
        "पहले sort करो|आज के mails पहले sort करो|pehle sort karo|सिर्फ AI वाले mails दिखाओ|sirf ye use karo|AI use करो|\
         पहले फैसला करो|पहले फ़ैसले लो|पहले फैसला लो|முதல்ல முடிவு எடு|फ़ैसला पहले लो|पहले decisions पढ़ो|Jev से बात करो|Jev se paisa lo|Gemini use karo|Sam से decisions लो|\
         वो कैसे decide करता है|वो क्या use करता है|यह क्या है|மட்டும்|AI மட்டும் தேடு|முதல்ல sort பண்ணு|நான் copy பண்ண text use பண்ணு|\
         key copy करो|मैंने key copy की है|key use करो|शुरू में decisions लिखो|AI మాత్రమే వద్దు|সিদ্ধান্ত|শুধু AI না",
    );
}

/// The words of a translation count like English ones, if the name of the way is in their own words, too.
#[test]
fn a_translation_says_it_as_well() {
    for (words, english, way) in [
        ("ഇനി എഐ മാത്രം മതി", "Use AI only from now on.", AiOnly),
        ("सिर्फ AI से काम चलाओ", "Use AI only.", AiOnly),
        (
            "अब decisions first वाला चलाओ",
            "Use decisions first now.",
            DecisionsFirst,
        ),
        ("sort first वाला चलाओ", "Use sort first.", SortFirst),
    ] {
        let about = about_deciding(&Wish::spoken(words, Some(english)));
        assert_eq!(about, Some(AboutDeciding::Way(way)), "{words}");
    }
}

/// An order of every day, and in English it sounds like the name of a way.
#[test]
fn a_translation_that_sounds_like_a_way_is_none() {
    for (words, english) in [
        ("முதல்ல sort பண்ணு", "Sort first."),
        ("पहले sort करो", "Sort first."),
        ("पहले इसको छाँटो", "Sort first."),
        ("पहले फैसला लो", "Take the decision first."),
        ("முதல்ல முடிவு எடு", "Take the decisions first."),
        ("पहले फ़ैसले लो", "Decisions first."),
        ("फ़ैसलों का इस्तेमाल करो", "Use the decisions."),
        ("फ़ैसले मत लो", "No decisions."),
    ] {
        let about = about_deciding(&Wish::spoken(words, Some(english)));
        assert_eq!(about, None, "{words}");
    }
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
