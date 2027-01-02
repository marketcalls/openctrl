//! What people call out so that openctrl ends something, or waits.

/// Ends a task when nothing else is said, or only [`DO`](super::DO) with it. The words for "closed" are among them, because "closed, do"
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
    "മതി",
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

/// Those of them that only say "not needed" or "enough".
pub const ENOUGH: &[&str] = &[
    "बस",
    "bas",
    "போதும்",
    "வேண்டாம்",
    "வேணாம்",
    "podhum",
    "pothum",
    "vendam",
    "venam",
    "മതി",
];

/// "Leave it" and "never mind": they end a task and never a recording.
pub const NEVER_MIND: &[&str] = &[
    "रहने दो",
    "रहने दीजिए",
    "छोड़ो",
    "छोडो",
    "छोड़ दो",
    "छोड दो",
    "जाने दो",
    "rehne do",
    "rahne do",
    "chhodo",
    "chodo",
    "chhod do",
    "chod do",
    "jaane do",
    "jane do",
    "விடு",
    "விடுங்க",
    "விட்டுடு",
    "விட்டுடுங்க",
    "vidu",
    "vidunga",
    "vittudu",
];

/// "The task" and "the work", as in "stop the task".
pub const TASK: &[&str] = &["टास्क", "काम", "kaam", "டாஸ்க்", "வேலை", "வேலையை", "velaiyai"];

/// "Closed", as in "browser बंद करो".
pub const CLOSED: &[&str] = &["बंद", "বন্ধ", "બંધ", "ਬੰਦ", "ବନ୍ଦ", "بند", "bandh", "band"];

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
    // "Enough" in Malayalam. Alone it can be a name.
    "mathi",
];

/// "Wait", also the English word in the letters of the language. Those of [`STOP`] that say it as well end the task.
pub const WAIT: &[&str] = &[
    "वेट",
    "ठहरो",
    "ठहरिए",
    "இரு",
    "இருங்க",
    "பொறு",
    "பொறுங்க",
    "வெயிட்",
    "iru",
    "irunga",
    "poru",
    "porunga",
];
