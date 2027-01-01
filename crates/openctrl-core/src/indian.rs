//! The few words of Indian languages that openctrl knows without any AI, all in one place, so that people who speak them can
//! correct them. A service for speech writes them in their own letters or in Latin ones, so both are here.

pub(crate) mod album;
pub mod asks;
pub(crate) mod choosing;
pub(crate) mod film;
pub mod hearing;
pub mod language;
pub mod library;
pub mod orders;
pub(crate) mod pictures;
pub(crate) mod slides;
pub(crate) mod sounds;
pub(crate) mod taking;
pub(crate) mod writing;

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

/// "Write", also before "give" as in "लिख दो".
const WRITE: &[&str] = &[
    "लिखो",
    "लिखें",
    "लिखिए",
    "लिख",
    "लिहा",
    "likho",
    "likh",
    "எழுது",
    "எழுதுங்க",
    "எழுதுங்கள்",
    "ezhuthu",
    "eluthu",
    "రాయి",
    "రాయండి",
    "ಬರೆ",
    "ಬರೆಯಿರಿ",
    "എഴുതൂ",
    "എഴുതുക",
    "লেখো",
    "লিখো",
    "লিখুন",
    "લખો",
    "ਲਿਖੋ",
    "لکھو",
];

const THIS: &[&str] = &[
    "यह",
    "ये",
    "इसे",
    "हे",
    "yeh",
    "ye",
    "ise",
    "இதை",
    "దీన్ని",
    "ಇದನ್ನು",
    "ഇത്",
    "এটা",
    "આ",
    "ਇਹ",
    "یہ",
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

/// "One" and "a", as in "एक मिनट".
pub const ONE: &[&str] = &[
    "एक",
    "ek",
    "ஒரு",
    "oru",
    "ఒక్క",
    "ఒక",
    "okka",
    "oka",
    "ಒಂದು",
    "ondu",
    "ഒരു",
    "এক",
    "એક",
    "ਇੱਕ",
    "ਇਕ",
    "ଏକ",
    "ایک",
];

/// "Minute", "second" and "moment". With [`ONE`] they ask to wait.
pub const MOMENT: &[&str] = &[
    "मिनट",
    "मिनिट",
    "सेकंड",
    "सेकेंड",
    "सेकंद",
    "पल",
    "நிமிஷம்",
    "நிமிடம்",
    "செகண்ட்",
    "நொடி",
    "nimisham",
    "nimidam",
    "నిమిషం",
    "సెకను",
    "ನಿಮಿಷ",
    "nimisha",
    "മിനിറ്റ്",
    "നിമിഷം",
    "মিনিট",
    "সেকেন্ড",
    "મિનિટ",
    "સેકન્ડ",
    "ਮਿੰਟ",
    "ਸਕਿੰਟ",
    "ମିନିଟ",
    "منٹ",
    "سیکنڈ",
];

/// "Do it again". Each is also in the list below, because a task that ended in the middle goes on with them.
pub const AGAIN: &[&str] = &[
    "फिर से करो",
    "फिर से कोशिश करो",
    "phir se karo",
    "phir se koshish karo",
    "மறுபடியும் பண்ணு",
    "திரும்ப பண்ணு",
    "marupadiyum pannu",
    "thirumba pannu",
];

/// Whole sentences that are certain without any AI.
pub const SHORT: &[(Short, &[&str])] = &[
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
            "जी नहीं",
            "nahi",
            "nahin",
            "ji nahi",
            "ji nahin",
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

const PLAYS_IN_ENGLISH: &[&str] = &["music", "song", "video", "film", "movie"];
/// What can play, also the English words in the letters of the language. The longer forms are what it is called as the object.
const PLAYS: &[&str] = &[
    // Hindi and Marathi
    "गाना",
    "गाने",
    "गाणं",
    "गाणे",
    "गाणी",
    "संगीत",
    "म्यूजिक",
    "म्यूज़िक",
    "वीडियो",
    "फिल्म",
    "फ़िल्म",
    "gaana",
    "gana",
    "gaane",
    // Tamil
    "பாட்டு",
    "பாட்டை",
    "மியூசிக்",
    "மியூசிக்கை",
    "வீடியோ",
    "வீடியோவை",
    "paattu",
    "paatu",
    "pattu",
    // Telugu, Kannada and Malayalam
    "పాట",
    "మ్యూజిక్",
    "వీడియో",
    "ಹಾಡು",
    "ಹಾಡನ್ನು",
    "ವಿಡಿಯೋ",
    "പാട്ട്",
    "വീഡിയോ",
    // Bengali, Gujarati, Punjabi, Odia and Urdu
    "গান",
    "গানটা",
    "ভিডিও",
    "ગીત",
    "વીડિયો",
    "ਗਾਣਾ",
    "ਵੀਡੀਓ",
    "ଗୀତ",
    "گانا",
    "ویڈیو",
];

/// "Open" in one word. It comes last, as in "Chrome खोलो".
pub const OPEN: &[&str] = &[
    "खोलो",
    "खोलें",
    "खोलिए",
    "खोल",
    "खोलना",
    "खोलिये",
    "उघडा",
    "उघड",
    "kholo",
    "khol",
    "kholna",
    "kholiye",
    "திற",
    "திறங்க",
    "தெற",
    "தெறங்க",
    "திறக்கவும்",
    "thira",
    "thera",
    "thora",
    "thiranga",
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

/// The English "open" in the letters of the language.
const ENGLISH_OPEN: &[&str] = &[
    "open",
    "ओपन",
    "ஓபன்",
    "ఓపెన్",
    "ಓಪನ್",
    "ഓപ്പൺ",
    "ওপেন",
    "ઓપન",
    "ਓਪਨ",
];

const ENGLISH_CLOSE: &[&str] = &["close", "क्लोज", "क्लोज़", "க்ளோஸ்", "கிளோஸ்"];

/// "Close" in one word, as in "Mail மூடு".
const CLOSE: &[&str] = &["மூடு", "மூடுங்க", "moodu", "moodunga"];

/// More forms of [`DO`], as in "Mail open kar do" and "Mail open panna mudiyuma". None of them says "do not".
const DOING: &[&str] = &[
    "kar",
    "kardo",
    "karna",
    "kariye",
    "करना",
    "करिए",
    "करिये",
    "panna",
    "பண்ண",
    "பண்ணுடா",
    "பண்ணவும்",
    "செய்யவும்",
];

/// Only "do", without the words that also begin a text, such as "give".
const DOES: &[&str] = &[
    "करो",
    "करें",
    "कीजिए",
    "करिए",
    "करिये",
    "karo",
    "kijiye",
    "kariye",
    "kardo",
    "பண்ணு",
    "பண்ணுங்க",
    "பண்ணுங்கள்",
    "பண்ணிடு",
    "pannu",
    "pannunga",
    "pannidu",
    "చెయ్",
    "చెయ్యి",
    "చేయి",
    "చేయండి",
    "cheyyi",
    "cheyandi",
    "ಮಾಡು",
    "ಮಾಡಿ",
    "maadu",
    "maadi",
    "ചെയ്യൂ",
    "ചെയ്യുക",
    "cheyyu",
    "করো",
    "করুন",
    "koro",
    "કરો",
    "ਕਰੋ",
    "کرو",
];
const THAT: &[&str] = &["कि", "ki"];

/// What people add to such a verb: "give", "can you" and "I have to". It says nothing without one.
const ADDED: &[&str] = &[
    "do",
    "de",
    "दे",
    "दीजिए",
    "दीजिये",
    "dijiye",
    "है",
    "hai",
    "सकते",
    "sakte",
    "हो",
    "ho",
    "क्या",
    "kya",
    "முடியுமா",
    "mudiyuma",
];

/// Before a verb, "na" says "do not". At the end it is only a "please".
const AT_THE_END: &[&str] = &["na", "ना", "न", "da", "டா"];

/// "Please", "now", "hey", "then", "I" and "you", with which a command begins or ends.
pub const LEADS: &[&str] = &[
    "please",
    "now",
    "ok",
    "okay",
    "कृपया",
    "अभी",
    "abhi",
    "अब",
    "ab",
    "ज़रा",
    "जरा",
    "zara",
    "jara",
    "एक",
    "ek",
    "बार",
    "baar",
    "भाई",
    "bhai",
    "यार",
    "yaar",
    "अरे",
    "arre",
    "अच्छा",
    "accha",
    "acha",
    "हाँ",
    "हां",
    "haan",
    "और",
    "aur",
    "फिर",
    "phir",
    "तो",
    "toh",
    "मुझे",
    "mujhe",
    "क्या",
    "kya",
    "तुम",
    "tum",
    "आप",
    "aap",
    "இப்போ",
    "இப்ப",
    "ippo",
    "ippa",
    "கொஞ்சம்",
    "konjam",
    "சரி",
    "seri",
    "sari",
    "எனக்கு",
    "enakku",
    "நீ",
    "nee",
    "நீங்க",
    "neenga",
    "அப்புறம்",
    "அப்பறம்",
    "appuram",
    "apuram",
    "apram",
    "దయచేసి",
];

/// "No" and "wait". It can also turn a command around, as in "Mail नहीं खोलना", so only an address may begin after it.
pub const NO: &[&str] = &["नहीं", "nahi", "nahin", "இல்ல", "illa"];

/// Behind the name of what is opened, as in "Chrome को खोलो".
const OBJECT: &[&str] = &["को", "ko", "ஐ", "ah"];
/// "To", as in "example.com पर जाओ" and "example.com ku po", and "go".
const ONTO: &[&str] = &["पर", "par", "pe", "ku", "க்கு"];
const GO: &[&str] = &[
    "जाओ",
    "जाइए",
    "jao",
    "jaao",
    "jaiye",
    "போ",
    "போங்க",
    "po",
    "ponga",
];

/// "Screenshot" is the English word everywhere, in the letters of the language.
const SCREENSHOT: &[&str] = &[
    "screenshot",
    "स्क्रीनशॉट",
    "ஸ்கிரீன்ஷாட்",
    "ஸ்க்ரீன்ஷாட்",
    "ஸ்கிரீன்ஷாட்டை",
    "ஸ்க்ரீன்ஷாட்டை",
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

/// The speaker will go on: "and", "then", "or", "but", "to" and "of", and "having done", as in "Chrome open பண்ணி".
const GOES_ON: &[&str] = &[
    "को",
    "में",
    "पर",
    "से",
    "का",
    "की",
    "के",
    "ko",
    "mein",
    "ke",
    "ki",
    "मुझे",
    "mujhe",
    "बाद",
    "baad",
    "लेकिन",
    "lekin",
    "मगर",
    "magar",
    "par",
    "కానీ",
    "కాని",
    "kaani",
    "ಆದರೆ",
    "aadre",
    "പക്ഷേ",
    "പക്ഷെ",
    "pakshe",
    "কিন্তু",
    "kintu",
    "पण",
    "પણ",
    "ਪਰ",
    "ਨੂੰ",
    "لیکن",
    "مگر",
    "तो",
    "toh",
    "कि",
    "अगर",
    "agar",
    "मतलब",
    "matlab",
    "ku",
    "kitta",
    "ஆனா",
    "ஆனால்",
    "aana",
    "அதாவது",
    "அப்பறம்",
    "apram",
    "apuram",
    "pannitu",
    "pannittu",
    "திறந்து",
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

/// Whether the speaker will go on after this word.
pub fn goes_on(word: &str) -> bool {
    // "To Sam" is one word in Tamil, and so is "having done" there and in Hindi. "कर" alone says to do it.
    let ends = ["க்கு", "கிட்ட", "ிட்டு", "कर", "kku", "kitta"]
        .iter()
        .any(|end| word.ends_with(end));
    is(GOES_ON, word) || ends && word != "कर"
}

/// A text without the "do" before it: "type करो hello" and "type kar do ki hello". "Type कर विभाग" is about taxes.
pub fn after_do(text: &str) -> &str {
    let (first, rest) = first_word(text);
    let (second, after) = first_word(rest);
    let gives = is(&["दो", "दे", "दीजिए", "do", "de", "dijiye"], second);
    let rest = if is(DOES, first) {
        rest
    } else if is(&["कर", "kar"], first) && gives {
        after
    } else {
        return text;
    };
    match first_word(rest) {
        (that, text) if is(THAT, that) => text,
        _ => rest,
    }
}

/// Without its marks, and what stands behind it.
fn first_word(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    (without_marks(&text[..end]), text[end..].trim_start())
}

/// With a space where a name in Latin letters ends and an Indian ending begins, as in "Samக்கு".
pub fn without_endings(text: &str) -> String {
    let mut apart = String::with_capacity(text.len());
    for c in text.chars() {
        let is_indian = ('\u{900}'..='\u{d7f}').contains(&c);
        if is_indian && apart.ends_with(|c: char| c.is_ascii_alphanumeric()) {
            apart.push(' ');
        }
        apart.push(c);
    }
    apart
}

fn without_marks(word: &str) -> &str {
    word.trim_matches(|c: char| c.is_ascii_punctuation() || "।۔؟“”‘’…".contains(c))
}

fn is(of: &[&str], word: &str) -> bool {
    of.contains(&word.to_lowercase().as_str())
}

fn does(word: &str) -> bool {
    is(DO, word) || is(DOING, word)
}

/// Whether the words after an address say to open it, as in "example.com ko kholo".
pub fn opens(after: &[&str]) -> bool {
    match after {
        [onto, go, ..] if is(ONTO, onto) && is(GO, go) => true,
        [object, rest @ ..] if is(OBJECT, object) => opens(rest),
        [open, verb, ..] if is(ENGLISH_OPEN, open) => does(verb),
        [open] if is(ENGLISH_OPEN, open) => true,
        [open, ..] => is(OPEN, open),
        [] => false,
    }
}

/// Without what people put around a command.
fn command(text: &str) -> Vec<&str> {
    let sign = |c: char| ".,!?।۔؟".contains(c);
    let words = text.split_whitespace();
    let words = words.map(|word| word.trim_end_matches(sign));
    let mut words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    if words.len() > 1 {
        words.pop_if(|word| is(AT_THE_END, word));
    }
    let is_lead = |word: &&str| is(LEADS, word);
    let begin = words.iter().take_while(|word| is_lead(word)).count();
    let end = words.iter().rposition(|word| !is_lead(word));
    words.truncate(end.map_or(0, |end| end + 1));
    words.drain(..begin.min(words.len()));
    words
}

/// "Scroll down" for "scroll down करो". Nothing if no such verb is at the end.
pub fn without_do(text: &str) -> Option<String> {
    let words = command(text);
    let end = verbs(&words)?;
    (end < words.len() && does(words[end])).then(|| words[..end].join(" "))
}

/// Where the words begin that only say to do it.
fn verbs(words: &[&str]) -> Option<usize> {
    let last = words
        .iter()
        .rposition(|word| !does(word) && !is(ADDED, word));
    last.map(|last| last + 1)
}

/// "Write" for "यह लिखो" and "do" for "कर दो". Nothing if there is more in the words.
pub fn write_or_do(words: &[&str]) -> Option<&'static str> {
    let words = match words {
        [this, rest @ ..] if is(THIS, this) => rest,
        words => words,
    };
    match words {
        [write] if is(WRITE, write) => Some("write"),
        [write, give] if is(WRITE, write) && does(give) => Some("write"),
        [_, ..] if words.iter().all(|word| does(word)) => Some("do"),
        _ => None,
    }
}

/// Whether they only say to stop what plays, as in "गाना बंद करो" and "music stop பண்ணு".
pub fn stops_what_plays(text: &str) -> bool {
    let words = command(text);
    let [what, verbs @ ..] = &words[..] else {
        return false;
    };
    let verbs = match verbs {
        [object, verbs @ ..] if is(OBJECT, object) => verbs,
        verbs => verbs,
    };
    let stops = |word: &str| is(STOP, word) || is(&["stop", "pause", "off"], word);
    // "Closed" alone only says how it is, and "music band" is something else.
    let is_closed =
        verbs.iter().any(|word| is(CLOSED, word)) && verbs.iter().any(|word| does(word));
    let is_known = |word: &&str| stops(word) || is(CLOSED, word) || does(word);
    (is(PLAYS, what) || is(PLAYS_IN_ENGLISH, what))
        && (is_closed || verbs.iter().any(|word| stops(word)))
        && verbs.iter().all(is_known)
}

/// The same command as in English, if the words that say what to do are at the end: "Chrome खोलो" is "open Chrome".
pub fn in_english(text: &str) -> Option<String> {
    let words = command(text);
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
    let end = verbs(&words)?;
    if let [name @ .., onto, go] = &words[..]
        && is(ONTO, onto)
        && is(GO, go)
    {
        return Some(format!("go to {}", name.join(" ")));
    }
    let (what, mut name) = words[..end].split_last()?;
    let said = &words[end..];
    // "Mail open है" only says or asks how it is.
    let is_done = said.first().is_some_and(|word| does(word));
    let verb = match said {
        _ if is(OPEN, what) => "open",
        // Some keep this order in English: "Calculator open."
        _ if is(ENGLISH_OPEN, what) && (said.is_empty() || is_done) => "open",
        _ if is(ENGLISH_CLOSE, what) && (said.is_empty() || is_done) => "close",
        _ if is(CLOSE, what) || is_done && is(CLOSED, what) => "close",
        _ => return None,
    };
    while let [rest @ .., last] = name
        && (is(OBJECT, last) || is(LEADS, last))
    {
        name = rest;
    }
    let name = name.join(" ");
    let name = name.trim_end_matches("-ஐ").trim_end_matches('ஐ');
    if verb == "open" && is(SCREENSHOT, name) {
        return Some("open the screenshot".into());
    }
    Some(format!("{verb} {name}"))
}
