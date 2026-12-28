//! The few words of Indian languages that openctrl knows without any AI, all in one place, so that people who speak them can
//! correct them. A service for speech writes them in their own letters or in Latin ones, so both are here.

use crate::short::Short;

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
    "रुकें",
    "बस",
    "कैंसिल",
    "कैंसल",
    "ruko",
    "ruk",
    "roko",
    "bas",
    "thamba",
    // Tamil
    "நிறுத்து",
    "நிறுத்துங்க",
    "நிறுத்துங்கள்",
    "ஸ்டாப்",
    "நிறுத்துடா",
    "நிறுத்திடு",
    "போதும்",
    "வேண்டாம்",
    "வேணாம்",
    "கேன்சல்",
    "niruthu",
    "niruththu",
    "podhum",
    "pothum",
    "vendam",
    "venam",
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
    "दीजिए",
    "जाइए",
    "करा",
    "कर",
    "दो",
    "जाओ",
    "karo",
    "kijiye",
    "kar",
    "do",
    "dijiye",
    "jao",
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

/// "Hey", "no", "a little", "at once" and what else people call out around a stop.
pub const AROUND_STOP: &[&str] = &[
    "अरे",
    "नहीं",
    "नही",
    "ज़रा",
    "जरा",
    "अब",
    "तुरंत",
    "यार",
    "भाई",
    "प्लीज़",
    "are",
    "arre",
    "nahi",
    "nahin",
    "zara",
    "ab",
    "abhi",
    "yaar",
    "bhai",
    "உடனே",
    "இப்ப",
    "ஐயோ",
    "டேய்",
    "ப்ளீஸ்",
    "udane",
    "ippo",
    "ayyo",
    "da",
    "di",
    "pa",
];

/// Whole sentences that are certain without any AI.
pub const SHORT: &[(Short, &[&str])] = &[
    (
        Short::Wait,
        &[
            "एक मिनट",
            "एक मिनट रुको",
            "ek minute",
            "ek minute ruko",
            "ஒரு நிமிஷம்",
            "ஒரு நிமிடம்",
            "கொஞ்சம் இரு",
            "இருங்க",
            "oru nimisham",
            "konjam iru",
        ],
    ),
    (
        Short::GoOn,
        &[
            "जारी रखो",
            "जारी रखें",
            "चालू रखो",
            "आगे बढ़ो",
            "फिर से करो",
            "फिर से कोशिश करो",
            "jaari rakho",
            "chalu rakho",
            "aage badho",
            "phir se karo",
            "phir se koshish karo",
            "தொடரு",
            "தொடருங்க",
            "தொடருங்கள்",
            "மறுபடியும் பண்ணு",
            "திரும்ப பண்ணு",
            "thodaru",
            "marupadiyum pannu",
            "thirumba pannu",
        ],
    ),
    (
        Short::Yes,
        &[
            "हाँ",
            "हां",
            "जी हाँ",
            "जी हां",
            "जी",
            "ठीक है",
            "अच्छा",
            "haan",
            "ji haan",
            "theek hai",
            "thik hai",
            "accha",
            "achha",
            "ஆமா",
            "ஆமாம்",
            "ஆம்",
            "சரி",
            "aama",
            "aamaam",
            "sari",
            "seri",
            "అవును",
            "సరే",
            "avunu",
            "sare",
            "ಹೌದು",
            "ಸರಿ",
            "haudu",
            "അതെ",
            "ശരി",
            "হ্যাঁ",
            "ঠিক আছে",
            "હા",
            "હો",
            "हो",
            "ਹਾਂ",
            "ਠੀਕ ਹੈ",
            "ہاں",
            "ٹھیک ہے",
        ],
    ),
    (
        Short::No,
        &[
            "नहीं",
            "नही",
            "नाही",
            "nahi",
            "nahin",
            "இல்லை",
            "இல்ல",
            "illai",
            "illa",
            "లేదు",
            "కాదు",
            "ledu",
            "kaadu",
            "ಇಲ್ಲ",
            "ಬೇಡ",
            "ഇല്ല",
            "അല്ല",
            "না",
            "ના",
            "ਨਹੀਂ",
            "نہیں",
        ],
    ),
    (
        Short::Kind,
        &[
            "धन्यवाद",
            "शुक्रिया",
            "dhanyavad",
            "dhanyawad",
            "shukriya",
            "நன்றி",
            "nandri",
            "ధన్యవాదాలు",
            "ಧನ್ಯವಾದ",
            "ಧನ್ಯವಾದಗಳು",
            "നന്ദി",
            "ধন্যবাদ",
            "આભાર",
            "ਧੰਨਵਾਦ",
            "شکریہ",
        ],
    ),
    (
        Short::Leave,
        &[
            "बस इतना ही",
            "bas itna hi",
            "அவ்வளவு தான்",
            "அவ்வளவுதான்",
            "avvalavu than",
            "avlo dhan",
        ],
    ),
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

/// "Screenshot" is the English word everywhere, in the letters of the language.
const SCREENSHOT: &[&str] = &[
    "screenshot",
    "स्क्रीनशॉट",
    "ஸ்கிரீன்ஷாட்",
    "ஸ்க்ரீன்ஷாட்",
    "స్క్రీన్\u{200c}షాట్",
    "స్క్రీన్షాట్",
    "ಸ್ಕ್ರೀನ್\u{200c}ಶಾಟ್",
    "ಸ್ಕ್ರೀನ್ಶಾಟ್",
    "സ്ക്രീൻഷോട്ട്",
    "স্ক্রিনশট",
    "স্ক্ৰীণশ্বট",
    "સ્ક્રીનશોટ",
    "ਸਕਰੀਨਸ਼ਾਟ",
    "ਸਕ੍ਰੀਨਸ਼ਾਟ",
    "ସ୍କ୍ରିନସଟ୍",
];

/// "Take", as in "screenshot எடு".
const TAKE: &[&str] = &[
    "लो",
    "लें",
    "लीजिए",
    "ले",
    "घ्या",
    "घे",
    "lo",
    "lijiye",
    "எடு",
    "எடுங்க",
    "எடுங்கள்",
    "edu",
    "edunga",
    "తీసుకో",
    "తీసుకోండి",
    "తీయి",
    "teesuko",
    "ತೆಗೆ",
    "ತೆಗೆಯಿರಿ",
    "ತೆಗೆದುಕೊ",
    "ತೆಗೆದುಕೊಳ್ಳಿ",
    "tege",
    "എടുക്കൂ",
    "എടുക്കുക",
    "എടുക്ക്",
    "edukku",
    "নাও",
    "নিন",
    "তোলো",
    "nao",
    "લો",
    "ਲਓ",
    "ਲਵੋ",
    "ନିଅ",
    "ନିଅନ୍ତୁ",
    "لو",
];

/// "Of", as in "Mail का screenshot लो". Some of them are written as a word of their own.
const OF: &[&str] = &[
    "का",
    "की",
    "के",
    "ka",
    "ki",
    "ke",
    "चा",
    "cha",
    "oda",
    "odaiya",
    "ஓட",
    "உடைய",
    "yokka",
    "యొక్క",
    "ನ",
    "nte",
    "ന്റെ",
    "er",
    "এর",
    "nu",
    "નું",
    "નો",
    "da",
    "ਦਾ",
    "کا",
];

/// "Only", as in "Mail மட்டும் screenshot எடு".
const ONLY: &[&str] = &[
    "only",
    "just",
    "सिर्फ",
    "sirf",
    "केवल",
    "फक्त",
    "மட்டும்",
    "mattum",
    "మాత్రమే",
    "matrame",
    "ಮಾತ್ರ",
    "matra",
    "മാത്രം",
    "mathram",
    "শুধু",
    "shudhu",
    "ફક્ત",
    "ਸਿਰਫ਼",
    "صرف",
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
    let one = words
        .first()
        .is_some_and(|word| is(&["ek", "एक", "oru", "ஒரு"], word));
    if let [name, verbs @ ..] = &words[usize::from(one)..]
        && is(SCREENSHOT, name)
        && !verbs.is_empty()
        && verbs.iter().all(|word| is(TAKE, word) || is(DO, word))
    {
        return Some("take a screenshot".into());
    }
    if let Some(at) = words.iter().position(|word| is(SCREENSHOT, word))
        && let (name, [_, verbs @ ..]) = words.split_at(at)
        && !verbs.is_empty()
        && verbs.iter().all(|word| is(TAKE, word) || is(DO, word))
    {
        let name = name.iter().filter(|word| !is(ONLY, word) && !is(OF, word));
        let name: Vec<_> = name.copied().collect();
        return (!name.is_empty()).then(|| format!("take a screenshot of {}", name.join(" ")));
    }
    let done = words.iter().rposition(|word| !is(DO, word))? + 1;
    let does = done < words.len();
    let (what, name) = words[..done].split_last()?;
    let verb = match does {
        _ if is(OPEN, what) => "open",
        // Some keep this order in English: "Calculator open."
        _ if is(&["open"], what) => "open",
        _ if is(&["close"], what) || does && is(CLOSED, what) => "close",
        _ => return None,
    };
    Some(format!("{verb} {}", name.join(" ")))
}
