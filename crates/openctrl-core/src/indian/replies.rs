//! What people say to a question beside a bare yes or no: the verb of what shall happen, and "leave it". The verbs of Hindi and Tamil
//! for sending and deleting are in [`super::orders`], because there they are orders as well. Nobody who speaks these languages has
//! checked this list yet.

/// It refuses what was asked, and nothing else. While nobody asks, the same words end a task.
pub const LEAVE_IT: &[&str] = &[
    // Hindi and Marathi
    "रहने दो",
    "रहने दीजिए",
    "जाने दो",
    "छोड़ो",
    "छोड़ दो",
    "ज़रूरत नहीं",
    "जरूरत नहीं",
    "राहू दे",
    "राहू द्या",
    "rehne do",
    "rahne do",
    "jaane do",
    "jane do",
    "chhodo",
    "chodo",
    "chhod do",
    "zaroorat nahi",
    // Tamil
    "வேண்டாம்",
    "வேணாம்",
    "விடு",
    "விட்டுடு",
    "vendam",
    "vendaam",
    "venam",
    "venaam",
    "vidu",
    // Telugu, Kannada and Malayalam
    "వద్దులే",
    "వదిలెయ్",
    "వదిలేయ్",
    "vadiley",
    "ಬಿಡು",
    "ಬಿಡಿ",
    "bidu",
    "വിട്ടേക്ക്",
    "vittekku",
    // Bengali, Gujarati, Punjabi, Odia and Urdu
    "থাক",
    "বাদ দাও",
    "দরকার নেই",
    "thak",
    "રહેવા દો",
    "જવા દો",
    "ਰਹਿਣ ਦਿਓ",
    "ਛੱਡੋ",
    "ଥାଉ",
    "رہنے دو",
    "جانے دو",
    "چھوڑو",
];

/// "This" and "it".
pub const IT: &[&str] = &[
    "इसे",
    "इसको",
    "उसे",
    "उसको",
    "यह",
    "ये",
    "वो",
    "ise",
    "isko",
    "use",
    "usko",
    "yeh",
    "ye",
    "woh",
    "wo",
    "இதை",
    "அதை",
    "idhai",
    "adhai",
    "దీన్ని",
    "దాన్ని",
    "ಇದನ್ನು",
    "ಅದನ್ನು",
    "ഇത്",
    "അത്",
    "এটা",
    "ওটা",
    "eta",
    "हे",
    "ते",
    "આ",
    "તે",
    "ਇਹ",
    "ਇਸਨੂੰ",
    "یہ",
    "اسے",
];
/// "Message" in the letters of these languages.
pub const MESSAGE: &[&str] = &[
    "मैसेज",
    "मेसेज",
    "संदेश",
    "மெசேஜ்",
    "மெசேஜை",
    "செய்தி",
    "செய்தியை",
    "మెసేజ్",
    "ಮೆಸೇಜ್",
    "ಸಂದೇಶ",
    "മെസ്സേജ്",
    "മെസേജ്",
    "মেসেজ",
    "বার্তা",
    "મેસેજ",
    "સંદેશ",
    "ਮੈਸੇਜ",
    "ମେସେଜ",
    "میسج",
    "پیغام",
];
/// "To", behind a name.
pub const TO: &[&str] = &[
    "को",
    "ko",
    "க்கு",
    "ku",
    "kku",
    "కి",
    "కు",
    "ki",
    "ಗೆ",
    "ಕ್ಕೆ",
    "ge",
    "ന്",
    "ക്ക്",
    "কে",
    "ke",
    "ला",
    "la",
    "ને",
    "ne",
    "ਨੂੰ",
    "nu",
    "କୁ",
    "کو",
];

/// Of one verb: how it is ordered, and how it is forbidden in words that do not hold a no of their own.
struct Verb {
    english: &'static str,
    orders: &'static str,
    forbids: &'static str,
}

const VERBS: &[Verb] = &[
    Verb {
        english: "send",
        orders: "పంపు|పంపండి|పంపించు|పంపించండి|పంపెయ్|పంపేయ్|పంపెయ్యి|pampu|pampandi|pampinchu|pampinchandi|ಕಳುಹಿಸು|ಕಳುಹಿಸಿ|ಕಳಿಸು|ಕಳಿಸಿ|\
                 ಕಳುಹಿಸಿಬಿಡು|kaluhisu|kaluhisi|kalisu|kalisi|അയയ്ക്കൂ|അയക്കൂ|അയയ്ക്ക്|അയക്ക്|അയയ്ക്കുക|അയക്കുക|അയച്ചോ|അയച്ചോളൂ|ayakku|ayakkoo|ayacho|\
                 পাঠাও|পাঠান|পাঠিয়ে দাও|পাঠিয়ে দিন|pathao|pathan|pathiye dao|पाठव|पाठवा|पाठवून दे|पाठवून द्या|pathav|pathava|મોકલો|મોકલ|મોકલી દો|\
                 મોકલી આપો|moklo|mokli do|ਭੇਜੋ|ਭੇਜ|ਭੇਜ ਦਿਓ|ਭੇਜ ਦੇ|ପଠାଅ|ପଠାନ୍ତୁ|ପଠାଇ ଦିଅ|بھیجو|بھیج دو|بھیجیں|بھیج دیں",
        forbids: "పంపకు|పంపకండి|పంపవద్దు|పంపొద్దు|పంపించకు|పంపించొద్దు|pampaku|pampoddu|pampavaddu|ಕಳುಹಿಸಬೇಡ|ಕಳುಹಿಸಬೇಡಿ|ಕಳಿಸಬೇಡ|ಕಳಿಸಬೇಡಿ|\
                  kaluhisabeda|kalisabeda|അയയ്ക്കരുത്|അയക്കരുത്|അയയ്ക്കണ്ട|അയക്കണ്ട|അയയ്ക്കേണ്ട|അയക്കേണ്ട|ayakkaruthu|ayakkanda|পাঠিও না|\
                  পাঠিয়ো না|পাঠাবে না|পাঠাবেন না|pathio na|पाठवू नको|पाठवू नका|pathvu nako|મોકલશો નહીં|મોકલશો નહિ|મોકલતા નહીં",
    },
    Verb {
        english: "buy",
        orders: "खरीदो|ख़रीदो|खरीद लो|ख़रीद लो|खरीद लीजिए|kharido|khareedo|kharid lo|khareed lo|வாங்கு|வாங்குங்க|வாங்குங்கள்|வாங்கிடு|vaangu|\
                 vangu|vaangidu|vangidu|కొను|కొనండి|కొనెయ్|కొనేయ్|konu|konandi|koney|ಖರೀದಿಸು|ಖರೀದಿಸಿ|ಕೊಂಡುಕೊ|ಕೊಂಡುಕೊಳ್ಳಿ|kharidisu|kharidisi|\
                 വാങ്ങൂ|വാങ്ങുക|വാങ്ങിക്കോ|vaangoo|কেনো|কিনুন|কিনে নাও|কিনে ফেলো|keno|kine nao|विकत घे|विकत घ्या|खरेदी कर|खरेदी करा|vikat ghe|ખરીદો|\
                 ખરીદી લો|ਖਰੀਦੋ|ਖ਼ਰੀਦੋ|ਖਰੀਦ ਲਓ|ਖਰੀਦ ਲਵੋ|କିଣ|କିଣନ୍ତୁ|خریدو|خرید لو",
        forbids: "வாங்காதே|வாங்காத|வாங்காதீங்க|vaangaadhe|vangadhe|కొనకు|కొనవద్దు|కొనొద్దు|konaku|konoddu|ಖರೀದಿಸಬೇಡ|ಖರೀದಿಸಬೇಡಿ|വാങ്ങരുത്|\
                  വാങ്ങണ്ട|വാങ്ങേണ്ട|কিনো না|কিনবে না|विकत घेऊ नको|खरेदी करू नको|ખરીદશો નહીં",
    },
    Verb {
        english: "pay",
        orders: "भुगतान करो|भुगतान कर दो|पैसे दे दो|पैसे दो|पे करो|पे कर दो|bhugtan karo|bhugtan kar do|paise de do|பணம் கட்டு|பணம் செலுத்து|\
                 பே பண்ணு|panam kattu|చెల్లించు|చెల్లించండి|డబ్బు కట్టు|chellinchu|ಪಾವತಿಸು|ಪಾವತಿಸಿ|ಹಣ ಕಟ್ಟು|paavatisu|പണം അടയ്ക്കൂ|പണം അടക്കൂ|টাকা দাও|\
                 টাকা দিয়ে দাও|taka dao|पैसे दे|पैसे द्या|पैसे भर|પૈસા આપો|ચૂકવો|ચૂકવી દો|ਪੈਸੇ ਦਿਓ|ਪੈਸੇ ਦੇ ਦਿਓ|ପଇସା ଦିଅ|پیسے دو|پیسے دے دو",
        forbids: "చెల్లించకు|చెల్లించవద్దు|ಪಾವತಿಸಬೇಡ|টাকা দিও না|पैसे देऊ नको",
    },
    Verb {
        english: "delete",
        orders: "తొలగించు|తొలగించండి|తీసెయ్|తీసేయ్|tholaginchu|teesey|ಅಳಿಸು|ಅಳಿಸಿ|ತೆಗೆದುಹಾಕು|ತೆಗೆದುಹಾಕಿ|alisu|alisi|ഇല്ലാതാക്കൂ|ഇല്ലാതാക്കുക|\
                 മായ്ക്കൂ|മായ്ക്കുക|കളയൂ|মুছে দাও|মুছে দিন|মুছে ফেলো|মুছে ফেলুন|muche dao|muche felo|काढून टाक|काढून टाका|हटवा|पुसून टाक|\
                 kadhun tak|kadhun taka|કાઢી નાખો|કાઢી નાખ|ભૂંસી નાખો|kadhi nakho|ਮਿਟਾਓ|ਮਿਟਾ ਦਿਓ|ਹਟਾਓ|ਹਟਾ ਦਿਓ|ଡିଲିଟ କର|مٹاؤ|مٹا دو|ہٹاؤ|ہٹا دو",
        forbids: "తొలగించకు|తొలగించవద్దు|తీయకు|ಅಳಿಸಬೇಡ|ಅಳಿಸಬೇಡಿ|മായ്ക്കരുത്|കളയരുത്|കളയണ്ട|মুছো না|মুছবে না|काढू नको|काढू नका|हटवू नको|\
                  કાઢશો નહીં",
    },
    Verb {
        english: "cancel",
        orders: "रद्द करो|रद्द कर दो|रद्द कर दीजिए|रद्द कर|रद्द करा|radd karo|radd kar do|ரத்து செய்|ரத்து பண்ணு|ரத்து பண்ணுங்க|rathu pannu|\
                 రద్దు చెయ్యి|రద్దు చేయి|రద్దు చేయండి|raddu cheyyi|ರದ್ದು ಮಾಡು|ರದ್ದು ಮಾಡಿ|raddu maadu|റദ്ദാക്കൂ|റദ്ദാക്കുക|বাতিল করো|বাতিল করুন|\
                 batil koro|રદ કરો|રદ કરી દો|ਰੱਦ ਕਰੋ|ਰੱਦ ਕਰ ਦਿਓ|ବାତିଲ କର|منسوخ کرو|منسوخ کر دو",
        forbids: "",
    },
    Verb {
        english: "allow",
        orders: "अनुमति दो|अनुमति दे दो|इजाज़त दो|इजाजत दो|इजाज़त दे दो|इजाजत दे दो|anumati do|anumati de do|ijazat do|ijazat de do|அனுமதி|\
                 அனுமதிங்க|அனுமதி கொடு|அனுமதி குடு|anumathi|anumathi kodu|anumadhi kudu|అనుమతించు|అనుమతించండి|అనుమతి ఇవ్వు|anumathinchu|\
                 ಅನುಮತಿಸು|ಅನುಮತಿಸಿ|ಅನುಮತಿ ನೀಡು|ಅನುಮತಿ ಕೊಡು|അനുവദിക്കൂ|അനുവദിക്കുക|অনুমতি দাও|অনুমতি দিন|anumoti dao|परवानगी दे|परवानगी द्या|\
                 પરવાનગી આપો|મંજૂરી આપો|ਇਜਾਜ਼ਤ ਦਿਓ|ਇਜਾਜ਼ਤ ਦੇ ਦਿਓ|ଅନୁମତି ଦିଅ|اجازت دو|اجازت دے دو",
        forbids: "அனுமதிக்காதே|అనుమతించకు|అనుమతించవద్దు|ಅನುಮತಿಸಬೇಡ|അനുവദിക്കരുത്",
    },
    Verb {
        english: "sign out",
        orders: "साइन आउट करो|साइन आउट कर दो|साइन आउट|लॉग आउट करो|लॉग आउट कर दो|sign out karo|sign out kar do|log out kar do|சைன் அவுட் பண்ணு|\
                 லாக் அவுட் பண்ணு|sign out pannu|సైన్ అవుట్ చెయ్యి|ಸೈನ್ ಔಟ್ ಮಾಡು|സൈൻ ഔട്ട് ചെയ്യൂ|সাইন আউট করো|साइन आउट करा|સાઇન આઉટ કરો|\
                 ਸਾਈਨ ਆਊਟ ਕਰੋ|سائن آؤٹ کرو",
        forbids: "",
    },
];

/// A no before such a verb or behind it.
const NOT: &[&str] = &[
    "मत",
    "न",
    "नहीं",
    "नको",
    "नका",
    "mat",
    "nahi",
    "nahin",
    "nako",
    "வேண்டாம்",
    "வேணாம்",
    "vendam",
    "venam",
    "వద్దు",
    "vaddu",
    "ಬೇಡ",
    "beda",
    "വേണ്ട",
    "venda",
    "না",
    "na",
    "ન",
    "ના",
    "નહીં",
    "નહિ",
    "ਨਾ",
    "ਨਹੀਂ",
    "ନାହିଁ",
    "ନା",
    "مت",
    "نہ",
    "نہیں",
];

/// "Send it" for "పంపు" and "dont send it" for "পাঠিও না". Nothing if there is more in it, or a word that is not known here.
pub fn in_english(words: &str) -> Option<String> {
    let of = |list: &str, words: &str| list.split('|').any(|it| !it.is_empty() && it == words);
    let verb = |words: &str| VERBS.iter().find(|it| of(it.orders, words));
    if let Some(verb) = verb(words) {
        return Some(format!("{} it", verb.english));
    }
    let without_no = || {
        let all: Vec<_> = words.split_whitespace().collect();
        let rest = match &all[..] {
            [no, rest @ ..] if NOT.contains(no) => rest,
            [rest @ .., no] if NOT.contains(no) => rest,
            _ => return None,
        };
        verb(&rest.join(" "))
    };
    let forbidden = VERBS.iter().find(|it| of(it.forbids, words));
    let forbidden = forbidden.or_else(without_no)?;
    Some(format!("dont {} it", forbidden.english))
}
