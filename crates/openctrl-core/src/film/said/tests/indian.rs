//! Hindi and Tamil, in their own letters and in Latin ones. Each sentence means the same as an English one, so that one is compared.

use super::*;
use crate::film::During;
use crate::short::{Short, short};

#[test]
fn a_recording_is_asked_for() {
    for (text, english) in [
        ("इस window को record करो", "record this window"),
        ("इस विंडो को रिकॉर्ड करो", "record this window"),
        ("is window ko record karo", "record this window"),
        ("पूरी स्क्रीन रिकॉर्ड करो", "record the whole screen"),
        ("screen record karo", "record the screen"),
        (
            "मेरी आवाज़ के साथ स्क्रीन रिकॉर्ड करो",
            "record the screen with my voice",
        ),
        (
            "screen ko meri awaaz ke saath record karo",
            "record the screen with my voice",
        ),
        (
            "इस विंडो को कैमरे के साथ रिकॉर्ड करो",
            "record this window with the camera",
        ),
        ("सिर्फ मेरी आवाज़ रिकॉर्ड करो", "record only my voice"),
        ("रिकॉर्डिंग शुरू करो", "start recording"),
        (
            "10 सेकंड बाद रिकॉर्डिंग शुरू करो",
            "start recording in 10 seconds",
        ),
        ("இந்த window-ஐ record பண்ணு", "record this window"),
        ("இந்த விண்டோவை ரெக்கார்ட் பண்ணு", "record this window"),
        ("indha window record pannu", "record this window"),
        ("ஸ்கிரீனை ரெக்கார்ட் பண்ணு", "record the screen"),
        ("முழு ஸ்கிரீனை ரெக்கார்ட் பண்ணுங்க", "record the whole screen"),
        ("என் குரலை மட்டும் ரெக்கார்ட் பண்ணு", "record only my voice"),
        (
            "என் குரல் உடன் ஸ்கிரீனை ரெக்கார்ட் பண்ணு",
            "record the screen with my voice",
        ),
        (
            "இந்த விண்டோவை என் குரலோடு ரெக்கார்ட் பண்ணு",
            "record this window with my voice",
        ),
        (
            "en kuraloda indha window record pannu",
            "record this window with my voice",
        ),
        (
            "ஸ்கிரீனை கேமராவுடன் ரெக்கார்ட் பண்ணு",
            "record the screen with the camera",
        ),
        ("ரெக்கார்டிங் ஆரம்பி", "start recording"),
        (
            "10 நொடி கழித்து ரெக்கார்டிங் ஆரம்பி",
            "start recording in 10 seconds",
        ),
    ] {
        let meant = read(english);
        assert!(meant.is_some(), "{english}");
        assert_eq!(read(text), meant, "{text}");
    }
    for text in [
        "यह गाना रिकॉर्ड करो",
        "इस call को record करो",
        "இந்த பாட்டை ரெக்கார்ட் பண்ணு",
        "स्क्रीन रिकॉर्ड मत करो",
        "record mat karo",
        "ரெக்கார்ட் பண்ணாதே",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn a_video_is_cut() {
    for (text, english) in [
        ("0:12 से 0:18 तक काट दो", "cut out from 0:12 to 0:18"),
        (
            "12 सेकंड से 18 सेकंड तक हटाओ",
            "cut out from 12 seconds to 18 seconds",
        ),
        ("बारह सेकंड से अठारह सेकंड तक काटो", "cut out from 0:12 to 0:18"),
        ("0:12 se 0:18 tak kaat do", "cut out from 0:12 to 0:18"),
        ("0:12 se 0:18 tak cut karo", "cut out from 0:12 to 0:18"),
        ("शुरुआत काट दो", "cut off the start"),
        ("आखिरी 10 सेकंड काट दो", "cut off the last ten seconds"),
        ("पहले 5 सेकंड काट दो", "cut off the first five seconds"),
        ("शुरू का एक सेकंड काट दो", "cut off the first second"),
        ("शुरू के 1 सेकंड काट दो", "cut off the first second"),
        ("शुरू के दस सेकंड हटा दो", "cut off the first ten seconds"),
        ("शुरुआत से 5 सेकंड काटो", "cut off the first five seconds"),
        ("अंत के 5 सेकंड काट दो", "cut off the last five seconds"),
        ("1:20 के बाद सब काट दो", "cut off everything after 1:20"),
        ("0:12 से पहले सब हटाओ", "cut off everything before 0:12"),
        ("इसे वापस लाओ", "bring it back"),
        ("wapas lao", "bring it back"),
        ("मेरे commands वापस लाओ", "bring my commands back"),
        ("नंबर 3 वापस लाओ", "bring back number 3"),
        ("number teen wapas lao", "bring back number 3"),
        ("நம்பர் 3 திரும்ப கொண்டு வா", "bring back number 3"),
        ("मेरी आवाज़ बढ़ाओ", "my voice louder"),
        ("meri awaaz tez karo", "my voice louder"),
        ("कंप्यूटर की आवाज़ कम करो", "the computer quieter"),
        ("कंप्यूटर की आवाज़ बंद करो", "mute the computer"),
        ("कैमरा हटाओ", "without the camera"),
        ("कैमरा छोटा करो", "the camera smaller"),
        ("कैमरा नीचे बाएँ रखो", "the camera bottom left"),
        ("ऊपर दाएँ कोना छिपाओ", "hide the top right corner"),
        (
            "0:05 से 0:20 तक ऊपर दाएँ कोना छिपाओ",
            "hide the top right corner from 0:05 to 0:20",
        ),
        ("email छुपाओ", "hide the email"),
        ("0:30 पर जाओ", "go to 0:30"),
        ("5 सेकंड पीछे जाओ", "back five seconds"),
        ("एक फ्रेम पीछे जाओ", "one picture back"),
        ("ek tasveer aage", "one picture further"),
        ("चलाओ", "play"),
        ("रोको", "pause"),
        ("सेव करो", "save it"),
        ("इसे GIF बनाओ", "save it as a gif"),
        ("gif mein save karo", "save it as a gif"),
        ("undo करो", "undo"),
        ("0:12 லிருந்து 0:18 வரை வெட்டு", "cut out from 0:12 to 0:18"),
        (
            "12 நொடியிலிருந்து 18 நொடி வரை வெட்டு",
            "cut out from 12 seconds to 18 seconds",
        ),
        ("0:12 irundhu 0:18 varai vettu", "cut out from 0:12 to 0:18"),
        ("ஆரம்பத்தை வெட்டு", "cut off the start"),
        ("கடைசி 10 நொடியை வெட்டு", "cut off the last ten seconds"),
        ("முதல் 5 நொடியை நீக்கு", "cut off the first five seconds"),
        ("முதல் 1 செகண்ட கட் பண்ணு", "cut off the first second"),
        ("ஆரம்பத்துல 5 செகண்ட் கட் பண்ணு", "cut off the first five seconds"),
        ("கடைசி பத்து செகண்டை நீக்கு", "cut off the last ten seconds"),
        (
            "1:20 க்கு பிறகு எல்லாத்தையும் வெட்டு",
            "cut off everything after 1:20",
        ),
        ("திரும்ப கொண்டு வா", "bring it back"),
        ("என் குரலை அதிகமாக்கு", "my voice louder"),
        ("என் குரலை குறை", "my voice quieter"),
        ("கம்ப்யூட்டரை ம்யூட் பண்ணு", "mute the computer"),
        ("கேமரா வேண்டாம்", "without the camera"),
        ("கேமராவை சின்னதாக்கு", "the camera smaller"),
        ("0:30 க்கு போ", "go to 0:30"),
        ("5 நொடி பின்னாடி போ", "back five seconds"),
        ("ஒரு ஃப்ரேம் பின்னாடி போ", "one picture back"),
        ("ஒரு படம் முன்னாடி போ", "one picture further"),
        ("ப்ளே பண்ணு", "play"),
        ("சேமி", "save it"),
        ("GIF ஆக சேமி", "save it as a gif"),
    ] {
        let meant = understand(english, &seen());
        assert!(matches!(meant, Said::Orders(_)), "{english}");
        assert_eq!(understand(text, &seen()), meant, "{text}");
    }
    for text in [
        "दूध काट दो",
        "0:12 से 0:18 तक मत काटो",
        "दरवाज़ा बंद करो",
        "0:12 வரை வெட்டாதே",
        "आवाज़ बंद करो",
    ] {
        let said = understand(text, &seen());
        assert!(!matches!(said, Said::Orders(_)), "{text}: {said:?}");
    }
}

/// Behind a verb of Bengali, "na" says not to do it.
#[test]
fn na_can_turn_an_order_round() {
    for text in ["undo koro na", "save koro na", "copy koro na"] {
        let said = understand(text, &seen());
        assert!(!matches!(said, Said::Orders(_)), "{text}: {said:?}");
    }
    let undone = understand("undo", &seen());
    assert_eq!(understand("undo karo na", &seen()), undone);
}

/// It is done with the video in front, so the AI that knows only that one is asked, and not the one for all apps.
#[test]
fn whoever_names_a_length_of_time_speaks_of_the_video() {
    for text in [
        "बीच के कुछ सेकंड हटा दो",
        "10 से 20 सेकंड के बीच वाला हिस्सा काट दो",
        "इसे 30 सेकंड का बनाओ",
        "நடுவுல இருக்கிற அஞ்சு செகண்ட வெட்டு",
        "வீடியோவை ஒரு நிமிஷமா மாத்து",
    ] {
        assert_eq!(understand(text, &seen()), Said::ForTheAi, "{text}");
    }
    for text in [
        "10 मिनट बाद मुझे याद दिलाओ",
        "அஞ்சு நிமிஷம் கழிச்சு ராஜுவை கூப்பிடு",
        "मीरा को एक मैसेज भेजो",
    ] {
        assert_eq!(understand(text, &seen()), Said::NotForTheVideo, "{text}");
    }
}

/// What the pages promise in English, and the same in Hindi and Tamil, as people say it.
const STEERS: &[(&str, During, &[&str])] = &[
    (
        "pause",
        During::Pause,
        &["पॉज़ करो", "பாஸ் பண்ணு", "pause karo"],
    ),
    (
        "pause the recording",
        During::Pause,
        &[
            "रिकॉर्डिंग पॉज़ करो",
            "रिकॉर्डिंग को पॉज़ करो",
            "ரெக்கார்டிங்கை பாஸ் பண்ணு",
            "வீடியோவை பாஸ் பண்ணு",
            "recording ko pause karo",
        ],
    ),
    (
        "pause for a moment",
        During::Pause,
        &[
            "रिकॉर्डिंग को थोड़ी देर रोको",
            "थोड़ी देर रुको",
            "थोड़ी देर के लिए रोक दो",
            "கொஞ்ச நேரம் நிறுத்து",
            "ரெக்கார்டிங்கை கொஞ்ச நேரம் நிறுத்து",
        ],
    ),
    (
        "wait",
        During::Pause,
        &["ठहरो", "इंतज़ार करो", "இரு", "காத்திரு"],
    ),
    ("continue", During::GoOn, &["जारी रखो", "தொடரு"]),
    (
        "continue recording",
        During::GoOn,
        &[
            "रिकॉर्डिंग जारी रखो",
            "रिकॉर्डिंग को जारी रखो",
            "रिकॉर्डिंग चालू रखो",
            "ரெக்கார்டிங்கை தொடரு",
            "ரெக்கார்டிங் தொடரட்டும்",
        ],
    ),
    (
        "start again",
        During::GoOn,
        &["फिर से शुरू करो", "रिकॉर्डिंग फिर से शुरू करो", "மறுபடியும் ஆரம்பி"],
    ),
    (
        "stop",
        During::Stop,
        &["रुको", "रोक दो", "நிறுத்து", "सब कुछ रोको"],
    ),
    (
        "stop recording",
        During::Stop,
        &[
            "रिकॉर्डिंग बंद करो",
            "रिकॉर्डिंग को बंद कर दो",
            "रिकॉर्डिंग रोको",
            "रिकॉर्डिंग रोक दीजिए",
            "रिकॉर्डिंग स्टॉप करो",
            "ரெக்கார்டிங்கை நிறுத்து",
            "ரெக்கார்டிங் நிறுத்துங்க",
            "ரெக்கார்டிங்கை நிறுத்திடு",
            "ரெக்கார்டிங் ஸ்டாப் பண்ணு",
            "recording band kar do",
        ],
    ),
    (
        "end the recording",
        During::Stop,
        &[
            "रिकॉर्डिंग खत्म करो",
            "रिकॉर्डिंग ख़त्म कर दो",
            "ரெக்கார்டிங்கை முடி",
            "recording khatam karo",
        ],
    ),
    (
        "stop the video",
        During::Stop,
        &[
            "वीडियो बंद करो",
            "वीडियो रोको",
            "வீடியோவை நிறுத்து",
            "video band karo",
        ],
    ),
    (
        "finish the video",
        During::Stop,
        &[
            "वीडियो खत्म करो",
            "वीडियो समाप्त करो",
            "வீடியோவை முடி",
            "வீடியோவை முடிச்சிடு",
        ],
    ),
    (
        "that is all",
        During::Stop,
        &["बस इतना ही", "அவ்வளவுதான்", "அவ்ளோதான்", "bas itna hi"],
    ),
    (
        "throw it away",
        During::ThrowAway,
        &["इसे फेंक दो", "இதை தூக்கி போடு"],
    ),
    (
        "delete this recording",
        During::ThrowAway,
        &[
            "रिकॉर्डिंग हटाओ",
            "यह रिकॉर्डिंग हटा दो",
            "रिकॉर्डिंग को मिटा दो",
            "रिकॉर्डिंग डिलीट करो",
            "ரெக்கார்டிங்கை அழி",
            "ரெக்கார்டிங்கை நீக்கு",
            "இந்த ரெக்கார்டிங்கை டெலீட் பண்ணு",
        ],
    ),
    (
        "remember this place",
        During::Mark,
        &["यह जगह याद रखो", "इस जगह को याद रखो", "இந்த இடத்தை ஞாபகம் வை"],
    ),
    (
        "set a marker",
        During::Mark,
        &[
            "मार्कर लगाओ",
            "यहाँ मार्कर लगाओ",
            "இங்க மார்க் பண்ணு",
            "இதை மார்க் பண்ணு",
        ],
    ),
];

#[test]
fn every_english_order_for_a_recording_has_its_hindi_and_tamil_one() {
    for (english, meant, others) in STEERS {
        for text in [&[*english], *others].concat() {
            assert_eq!(during(text), Some(*meant), "{text}, for {english}");
        }
    }
    // Said to those who watch the video, or for something else.
    for text in [
        "वीडियो हटाओ",
        "வீடியோவை நீக்கு",
        "दूसरी वीडियो बंद करो",
        "यह वीडियो यहाँ खत्म होता है",
        "थोड़ी देर",
        "रिकॉर्डिंग",
        "ரெக்கார்டிங்",
        "खत्म",
        "முடி",
        "ரெக்கார்டிங் முடிஞ்சதும் சொல்றேன்",
    ] {
        assert_eq!(during(text), None, "{text}");
    }
}

/// "Having ended it" and then what happens with the video, or an order of its own.
#[test]
fn what_ends_a_recording_can_be_followed_by_something() {
    for (text, then) in [
        ("रिकॉर्डिंग खत्म करके सेव करो", "सेव करो"),
        ("रिकॉर्डिंग खत्म करो और सेव करो", "सेव करो"),
        ("वीडियो बंद करो और सेव करो", "सेव करो"),
        ("ரெக்கார்டிங்கை முடிச்சு சேவ் பண்ணு", "சேவ் பண்ணு"),
        ("ரெக்கார்டிங்கை முடிச்சிட்டு சேமி", "சேமி"),
        ("வீடியோவை நிறுத்திட்டு சேமி", "சேமி"),
    ] {
        assert_eq!(ends_and(text).map(|it| it.then), Some(then), "{text}");
    }
}

#[test]
fn a_recording_can_be_steered() {
    for (text, meant) in [
        ("रुको", During::Stop),
        ("रिकॉर्डिंग बंद करो", During::Stop),
        ("நிறுத்து", During::Stop),
        ("niruthu", During::Stop),
        ("வேண்டாம் நிறுத்து", During::Stop),
        ("பதிவை நிறுத்து", During::Stop),
        ("पॉज़ करो", During::Pause),
        ("பாஸ் பண்ணு", During::Pause),
        ("जारी रखो", During::GoOn),
        ("தொடரு", During::GoOn),
        ("यहाँ निशान लगाओ", During::Mark),
        ("இங்க குறி", During::Mark),
        ("रिकॉर्डिंग हटाओ", During::ThrowAway),
    ] {
        assert_eq!(during(text), Some(meant), "{text}");
    }
    for text in [
        "मशीन बंद करो",
        "इस पेज को याद रखो",
        // "No, not needed" is what somebody says who explains something, as "never mind" in English.
        "வேண்டாம்",
        "வேணாம்",
        "vendam",
        "illa venam",
        "recording band koro na",
    ] {
        assert_eq!(during(text), None, "{text}");
    }
    // "Not needed" and "enough", as somebody says them in the middle of what they explain.
    for text in [
        "வேண்டாம்",
        "வேணாம்",
        "போதும்",
        "vendam",
        "podhum",
        "बस",
        "बस करो",
        "bas",
        "മതി",
    ] {
        assert_eq!(during(text), None, "{text}");
    }
    // "Leave it", and "stop the work".
    for text in [
        "रहने दो",
        "छोड़ो",
        "rehne do",
        "விடு",
        "விட்டுடு",
        "vidu",
        "काम बंद करो",
        "வேலையை நிறுத்து",
    ] {
        assert_eq!(during(text), None, "{text}");
        assert_eq!(short(text), Some(Short::Stop), "{text}");
    }
    for text in ["बस, रुको", "போதும், நிறுத்து"] {
        assert_eq!(during(text), Some(During::Stop), "{text}");
    }
}
