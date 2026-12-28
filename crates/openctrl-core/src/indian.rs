//! The few words of Indian languages that openctrl knows without any AI, all in one place, so that people who speak them can
//! correct them. A service for speech writes them in their own letters or in Latin ones, so both are here.

/// Ends a task when nothing else is said, or only [`DO`] with it. The words for "closed" are among them, because "closed, do"
/// is how many people say it.
pub const STOP: &[&str] = &[
    // Hindi, Marathi and Nepali
    "रुको",
    "रुकिए",
    "रुक",
    "रोको",
    "रोकिए",
    "रोक",
    "स्टॉप",
    "थांबा",
    "थांब",
    "थांबवा",
    "ruko",
    "roko",
    "thamba",
    // Tamil
    "நிறுத்து",
    "நிறுத்துங்க",
    "நிறுத்துங்கள்",
    "ஸ்டாப்",
    "niruthu",
    "niruththu",
    // Telugu
    "ఆపు",
    "ఆపండి",
    "ఆగు",
    "ఆగండి",
    "స్టాప్",
    "aapu",
    "aapandi",
    // Kannada
    "ನಿಲ್ಲಿಸು",
    "ನಿಲ್ಲಿಸಿ",
    "ನಿಲ್ಲು",
    "ಸ್ಟಾಪ್",
    "nillisu",
    "nillisi",
    // Malayalam, whose "r" can be written in two ways
    "നിർത്തൂ",
    "നിര്\u{200d}ത്തൂ",
    "നിർത്തുക",
    "നിര്\u{200d}ത്തുക",
    "സ്റ്റോപ്പ്",
    "nirthu",
    // Bengali and Assamese
    "থামো",
    "থামুন",
    "থামাও",
    "থামান",
    "স্টপ",
    "thamo",
    // Gujarati
    "રોકો",
    "થોભો",
    "અટકો",
    // Punjabi
    "ਰੁਕੋ",
    "ਰੋਕੋ",
    // Urdu
    "رکو",
    "روکو",
];

/// "Closed", as in "Chrome बंद करो".
pub const CLOSED: &[&str] = &["बंद", "বন্ধ", "બંધ", "ਬੰਦ", "ବନ୍ଦ", "بند", "bandh", "band"];

/// "Do", as in "Chrome open பண்ணு", and "give" and "go", which some add to it.
pub const DO: &[&str] = &[
    "करो",
    "करें",
    "कीजिए",
    "करा",
    "कर",
    "दो",
    "जाओ",
    "karo",
    "kijiye",
    "பண்ணு",
    "பண்ணுங்க",
    "பண்ணுங்கள்",
    "செய்",
    "pannu",
    "pannunga",
    "చెయ్",
    "చెయ్యి",
    "చేయి",
    "చేయండి",
    "chey",
    "cheyyi",
    "cheyandi",
    "ಮಾಡು",
    "ಮಾಡಿ",
    "maadu",
    "maadi",
    "madu",
    "madi",
    "ചെയ്യൂ",
    "ചെയ്യുക",
    "cheyyu",
    "করো",
    "করুন",
    "কর",
    "কৰক",
    "koro",
    "કરો",
    "ਕਰੋ",
    "କର",
    "କରନ୍ତୁ",
    "کرو",
];

/// "Please" and "now".
pub const POLITE: &[&str] = &["कृपया", "अभी", "இப்போ", "దయచేసి"];

/// "Open" in one word. It comes last, as in "Chrome खोलो".
pub const OPEN: &[&str] = &[
    "खोलो",
    "खोलें",
    "खोलिए",
    "खोल",
    "उघडा",
    "उघड",
    "kholo",
    "khol",
    "திற",
    "திறங்க",
    "thira",
    "తెరువు",
    "తెరవండి",
    "teruvu",
    "ತೆರೆ",
    "ತೆರೆಯಿರಿ",
    "തുറക്കൂ",
    "തുറക്കുക",
    "খোলো",
    "খুলুন",
    "খোল",
    "ખોલો",
    "ਖੋਲ੍ਹੋ",
    "ଖୋଲ",
    "کھولو",
];

/// The speaker will go on: "and", "then", "or", and "having done", as in "Chrome open பண்ணி".
pub const GOES_ON: &[&str] = &[
    "aur",
    "phir",
    "karke",
    "और",
    "फिर",
    "या",
    "करके",
    "matrum",
    "appuram",
    "panni",
    "மற்றும்",
    "அப்புறம்",
    "பிறகு",
    "அல்லது",
    "பண்ணி",
    "mariyu",
    "tarvata",
    "chesi",
    "మరియు",
    "తర్వాత",
    "లేదా",
    "చేసి",
    "mattu",
    "ಮತ್ತು",
    "ನಂತರ",
    "ಅಥವಾ",
    "pinne",
    "പിന്നെ",
    "അല്ലെങ്കിൽ",
    "tarpor",
    "আর",
    "এবং",
    "তারপর",
    "आणि",
    "किंवा",
    "અને",
    "ਅਤੇ",
];

/// The same command as in English, if the words that say what to do are at the end: "Chrome खोलो" is "open Chrome".
pub fn in_english(text: &str) -> Option<String> {
    let words: Vec<_> = text
        .split_whitespace()
        .map(|word| word.trim_end_matches(['.', '!', '।', '۔']))
        .filter(|word| !word.is_empty() && !POLITE.contains(word))
        .collect();
    let is = |of: &[&str], word: &str| of.contains(&word.to_lowercase().as_str());
    let done = words.iter().rposition(|word| !is(DO, word))? + 1;
    let does = done < words.len();
    let (what, name) = words[..done].split_last()?;
    let verb = match does {
        _ if is(OPEN, what) => "open",
        true if is(&["open"], what) => "open",
        true if is(&["close"], what) || is(CLOSED, what) => "close",
        _ => return None,
    };
    Some(format!("{verb} {}", name.join(" ")))
}
