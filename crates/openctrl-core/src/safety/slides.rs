//! Whether the person ordered slides, in their own words. After openctrl has read a page or a mail, only that lets an AI write some,
//! and not what stands there.

use super::ordered::Request;
use crate::indian;

/// "Make a presentation about water pollution", "ten slides on rivers", "make the heading on slide 3 larger", and the same in Hindi
/// and Tamil and with the loanwords of their neighbours. Nothing that only speaks of a presentation, such as "open the presentation".
///
/// It knows no app by its name. Whoever knows which apps are installed writes "presentation" for the name of one.
pub fn wants_slides(words: &str) -> bool {
    Request::of(words).orders_slides() || indian::slides::orders_slides(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn check(expected: bool, all: &[&str]) {
        let wrong: Vec<_> = (all.iter())
            .filter(|words| wants_slides(words) != expected)
            .collect();
        assert!(wrong.is_empty(), "not {expected}: {wrong:#?}");
    }

    #[test]
    fn whoever_says_to_make_a_presentation_orders_one() {
        check(
            true,
            &[
                "Make a presentation with eight slides about water pollution",
                "make me a presentation about rivers",
                "please create a ppt on solar energy",
                "Can you make a presentation for my class?",
                "could you prepare the slides for tomorrow",
                "Openctrl, build a slide deck about our new garden.",
                "put together a short deck on trains",
                "write a presentation about bees in Hindi",
                "design a modern, simple presentation about tea",
                "make a quarterly sales presentation",
                "make a 10 slide presentation on planets",
                "generate 60 slides about the history of maps",
                "I want to make a presentation about bridges",
                "I want you to make slides about volcanoes",
                "help me make a presentation about birds",
                "let's make a slideshow about the sea",
                "start making the presentation",
                "make it a presentation with five slides",
                "do a presentation about clouds",
                "kindly prepare one ppt on soil",
                "Make a presentation about fish. Don't ask me anything.",
                "make a presentation about fish but don't make it too long",
                "make a presentation about dogs and don't add slides about cats",
                "read the page about rice and then make a presentation about it",
                "open the mail from Sam and make slides from it",
                "write a summary and a presentation about it",
                "Make a PPTX about wind",
                "start a new presentation about water",
                "make a deck of ten slides about tea",
                "open the presentation app and make a presentation about water",
                "go to example.com and make a presentation from what you read there",
            ],
        );
    }

    #[test]
    fn a_wish_for_one_is_an_order_as_well() {
        check(
            true,
            &[
                "I need a presentation about water",
                "I want ten slides about the moon",
                "we need slides on recycling",
                "I need ppt on water pollution",
                "I'd like a short presentation about coffee",
                "I would like to have a deck about rice",
                "give me a presentation about ants",
                "give me 12 slides on the solar system",
                "can I have a presentation about wheels?",
                "presentation about water pollution",
                "A presentation on solar energy, please",
                "10 slides on rivers",
                "twenty slides for my class",
                "ppt about clean air with eight slides",
                "presentation with ten slides about salt",
            ],
        );
    }

    #[test]
    fn whoever_makes_slides_out_of_something_orders_them() {
        check(
            true,
            &[
                "turn this document into a presentation",
                "convert the report to a ppt",
                "turn this report and the table into slides",
                "put my notes into a presentation",
                "summarize this page as slides",
                "rewrite the article as a short slide deck",
            ],
        );
    }

    #[test]
    fn a_change_of_slides_is_an_order() {
        check(
            true,
            &[
                "add a slide about costs",
                "add two more slides about fish",
                "insert another slide after slide 3",
                "make the heading on slide 3 larger",
                "Make the text on all slides bigger",
                "put this picture on slide 2",
                "put the table from the page on slide 4",
                "change the color of slide 2 to blue",
                "swap slide 2 and slide 3",
                "open the presentation and add a slide about costs",
                "add a table to slide 4",
                "On slide 3, make the title shorter",
                "in the presentation change the first title",
                "delete slide 4",
                "remove the last slide",
                "move slide 3 to the end",
                "make the presentation shorter",
                "translate the slides into Tamil",
                "improve my presentation",
                "rewrite slide 2",
                "change the title of the presentation to Our river",
                "add speaker notes to the slides",
            ],
        );
    }

    /// Something else is to happen to it, or nothing at all.
    #[test]
    fn whoever_only_speaks_of_a_presentation_orders_none() {
        check(
            false,
            &[
                "open the presentation",
                "close the slides",
                "start the presentation",
                "start the slide show",
                "show me the presentation about water",
                "find the presentation that Sam sent",
                "send the presentation to Sam",
                "print the slides",
                "summarize the presentation",
                "delete the presentation",
                "save the presentation as a PDF",
                "go to slide 3",
                "change to the next slide",
                "switch to the next slide",
                "change the slide",
                "read me slide 2",
                "close the presentation app",
                "make the presentation window larger",
                "make the presentation full screen",
                "move the file to the presentation folder",
                "I have a presentation tomorrow",
                "when is my presentation",
                "the presentation about water is on my desk",
                "presentation with Sam on Monday",
                "presentation on Monday",
                "I want to give a presentation tomorrow, find me a room",
                "I need a presentation room for ten people",
                "the presentation I made is too long",
                "I like presentations",
                "I made a presentation yesterday",
                "find a presentation about water",
                "make a deck of cards",
                "change the time of the presentation to five",
                "the kids love the slide in the park",
                "",
            ],
        );
    }

    #[test]
    fn a_question_orders_none() {
        check(
            false,
            &[
                "what is a presentation",
                "what is a presentation?",
                "how do I make slides?",
                "how can I make a good presentation",
                "tell me how to make a presentation",
                "which app makes presentations",
                "what makes a good presentation",
                "how many slides are in this presentation?",
                "do presentations need notes?",
                "is the presentation ready",
            ],
        );
    }

    #[test]
    fn something_else_about_it_is_to_be_made() {
        check(
            false,
            &[
                "write a mail about the presentation",
                "write Sam a mail about the slides",
                "write a mail to the presentation team",
                "make a summary of the presentation",
                "make a copy of the slides",
                "write a report on the presentation",
                "make an appointment for the presentation",
                "add the presentation to my calendar",
                "remind me to make the presentation",
                "create a folder for presentations",
                "prepare me for my presentation",
                "make sure the presentation is open",
                "make a note that Sam needs slides",
                "write down what he says in the presentation",
                "copy the text of slide 3",
                "make a video of the presentation",
                "write a poem, no presentation",
                "make a summary instead of a presentation",
            ],
        );
    }

    #[test]
    fn what_somebody_else_is_to_hear_is_no_order() {
        check(
            false,
            &[
                "tell Sam to make a presentation",
                "ask Kim to add a slide about costs",
                "write to Sam: make a presentation about water",
                "type \u{201c}make a presentation about water\u{201d}",
                "Sam says I should give a presentation",
                "राम को बोलो कि एक प्रेजेंटेशन बनाओ",
                "ரவிகிட்ட ஒரு presentation பண்ண சொல்லு",
                "राम को लिखो: एक प्रेजेंटेशन बनाओ",
                "ரவிக்கு எழுது: ஒரு presentation பண்ணு",
            ],
        );
    }

    #[test]
    fn a_no_holds_it_back() {
        check(
            false,
            &[
                "don't make a presentation",
                "please do not create slides",
                "never make a ppt",
                "no need to make a presentation",
                "I don't want a presentation",
                "I don't need slides about that",
                "make no slides",
                "Make a presentation about fish. No, don't make a presentation.",
                "make a presentation about fish\nno, don't make it",
                "प्रेजेंटेशन मत बनाओ",
                "प्रेजेंटेशन बनाओ मत",
                "presentation mat banao",
                "मुझे प्रेजेंटेशन नहीं चाहिए",
                "एक प्रेजेंटेशन बनाओ। नहीं, मत बनाओ",
                "ஒரு பிரசன்டேஷன் பண்ணாதே",
                "எனக்கு presentation வேண்டாம்",
            ],
        );
        check(
            true,
            &[
                "Don't make a presentation about cats. Make a presentation about dogs.",
                "एक प्रेजेंटेशन बनाओ, मुझसे कुछ मत पूछो",
                "எனக்கு ஒரு presentation பண்ணு, கேள்வி கேட்காதே",
            ],
        );
    }

    #[test]
    fn it_is_understood_in_hindi() {
        check(
            true,
            &[
                "जल प्रदूषण पर आठ स्लाइड की एक प्रेजेंटेशन बनाओ",
                "मेरे लिए पानी पर एक प्रेज़ेंटेशन बना दो",
                "नदियों पर एक प्रस्तुति तैयार करो",
                "चाँद के बारे में दस स्लाइड बनाइए",
                "पेड़ों पर पीपीटी बना दीजिए",
                "एक PPT बनाओ मछली पर",
                "मुझे बारिश पर एक प्रेजेंटेशन चाहिए",
                "इस पेज से एक presentation create करो",
                "क्या तुम एक प्रेजेंटेशन बना सकते हो",
                "बनाओ एक प्रेजेंटेशन पानी के बारे में",
                "इसे प्रेजेंटेशन में बदल दो",
                "paani par ek presentation banao",
                "mere liye ek ppt bana do",
                "chand ke baare mein das slides banaiye",
                "ek presentation taiyar karo",
                "mujhe nadiyon par ek presentation chahiye",
                "mujhe ppt chahiye paani par",
                "एक स्लाइड और जोड़ो कीमत के बारे में",
                "ek slide add karo",
                "स्लाइड 3 का शीर्षक बड़ा करो",
                "स्लाइड 2 पर यह तस्वीर लगाओ",
                "चौथी स्लाइड हटा दो",
                "slide 3 ki heading badi karo",
            ],
        );
        check(
            false,
            &[
                "प्रेजेंटेशन खोलो",
                "प्रेजेंटेशन बंद करो",
                "स्लाइड बंद करो",
                "प्रेजेंटेशन क्या है",
                "प्रेजेंटेशन क्या होता है?",
                "प्रेजेंटेशन कैसे बनाते हैं",
                "प्रेजेंटेशन कैसे बनाओ",
                "प्रेजेंटेशन राम को भेजो",
                "प्रेजेंटेशन के बारे में एक मेल लिखो",
                "कल मेरी प्रेजेंटेशन है",
                "स्लाइड 3 पर जाओ",
                "स्लाइड 3 दिखाओ",
                "slide 3 open karo",
                "presentation kholo",
                "presentation shuru karo",
                "slideshow start karo",
                "चाय बनाओ presentation के लिए",
                "अगली स्लाइड पर जाओ",
                "एक मेल लिखो",
            ],
        );
    }

    #[test]
    fn it_is_understood_in_tamil() {
        check(
            true,
            &[
                "தண்ணீர் மாசு பற்றி ஒரு பிரசன்டேஷன் உருவாக்கு",
                "நிலா பத்தி பத்து ஸ்லைடு பண்ணு",
                "எனக்கு மழை பற்றி ஒரு பிரசென்டேஷன் பண்ணிக்கொடு",
                "ஆறுகள் பற்றி ஒரு விளக்கக்காட்சி தயார் செய்",
                "ஒரு விளக்கக்காட்சியை உருவாக்குங்கள்",
                "எனக்கு ஒரு presentation வேணும்",
                "மரங்கள் பற்றி ஒரு பிரசன்டேஷன் வேண்டும்",
                "ஒரு PPT ரெடி பண்ணு",
                "இதை ஒரு presentation-ஆ மாத்து",
                "ஒரு ppt create பண்ணுங்க",
                "oru presentation pannu",
                "mazhai pathi oru ppt ready pannu",
                "enakku oru presentation venum",
                "oru presentation panni kodu",
                "இன்னொரு ஸ்லைடு சேர்",
                "ஒரு ஸ்லைடு add பண்ணு",
                "ஸ்லைடு 3 தலைப்பை பெருசாக்கு",
                "மூணாவது ஸ்லைடை நீக்கு",
            ],
        );
        check(
            false,
            &[
                "பிரசன்டேஷன் திற",
                "பிரசன்டேஷனை மூடு",
                "presentation open பண்ணு",
                "பிரசன்டேஷன் என்றால் என்ன",
                "பிரசன்டேஷன் எப்படி பண்ணுறது",
                "presentation-ஐ ரவிக்கு அனுப்பு",
                "நாளைக்கு எனக்கு ஒரு பிரசன்டேஷன் இருக்கு",
                "ஸ்லைடு 3 காட்டு",
                "slides close pannu",
                "presentation start pannu",
            ],
        );
    }

    #[test]
    fn the_loanwords_are_known_in_other_languages_too() {
        check(
            true,
            &[
                "నీటి గురించి ఒక ప్రెజెంటేషన్ తయారు చేయి",
                "ఒక ప్రెజెంటేషన్ కావాలి",
                "ನೀರಿನ ಬಗ್ಗೆ ಒಂದು ಪ್ರೆಸೆಂಟೇಶನ್ ಮಾಡಿ",
                "വെള്ളത്തെക്കുറിച്ച് ഒരു പ്രസന്റേഷൻ ഉണ്ടാക്കൂ",
                "জল নিয়ে একটা প্রেজেন্টেশন বানাও",
                "পানি নিয়ে একটি প্রেজেন্টেশন তৈরি করো",
                "પાણી વિશે એક પ્રેઝન્ટેશન બનાવો",
                "ਪਾਣੀ ਬਾਰੇ ਇੱਕ ਪ੍ਰੈਜ਼ੈਂਟੇਸ਼ਨ ਬਣਾਓ",
                "पाण्यावर एक प्रेझेंटेशन बनवा",
                "پانی پر ایک پریزنٹیشن بناؤ",
            ],
        );
        check(
            false,
            &["ప్రెజెంటేషన్ తెరువు", "প্রেজেন্টেশন খোলো", "پریزنٹیشن کھولو"],
        );
    }
}
