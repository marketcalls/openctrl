//! What people ask and say about openctrl's own AI: "நீங்க எந்த AI use பண்றீங்க" and "आज से Codex use करो".

use super::without_marks;

/// "From now on". What comes after it is the same order as without it.
const FROM_NOW_ON: &[&str] = &[
    "अब से",
    "अभी से",
    "आज से",
    "ab se",
    "abhi se",
    "aaj se",
    "यापुढे",
    "आतापासून",
    "இனிமேல்",
    "இனிமே",
    "இனி",
    "இப்ப இருந்து",
    "இப்போதிலிருந்து",
    "inimel",
    "inime",
    "inimae",
    "ini",
    "ఇకనుండి",
    "ఇక నుండి",
    "ఇకపై",
    "ikanundi",
    "ikapai",
    "ಇನ್ನು ಮುಂದೆ",
    "ಇನ್ಮುಂದೆ",
    "innu munde",
    "ഇനി മുതൽ",
    "ഇനിമുതൽ",
    "ini muthal",
    "এখন থেকে",
    "ekhon theke",
    "હવેથી",
    "હવે થી",
    "ਹੁਣ ਤੋਂ",
];

pub(crate) const YOU: &[&str] = &[
    "तुम",
    "आप",
    "तू",
    "tum",
    "aap",
    "tu",
    "நீ",
    "நீங்க",
    "நீங்கள்",
    "nee",
    "neenga",
    "நீயா",
    "నువ్వు",
    "మీరు",
    "nuvvu",
    "meeru",
    "ನೀನು",
    "ನೀವು",
    "neenu",
    "neevu",
    "നീ",
    "നിങ്ങൾ",
    "ningal",
    "তুমি",
    "আপনি",
    "tumi",
    "apni",
    "તમે",
    "તું",
    "tame",
    "ਤੁਸੀਂ",
    "ਤੂੰ",
    "tusi",
];

/// Whoever asks for the "kaun sa" one says two words.
const WHICH: &[&str] = &[
    "कौन सा",
    "कौन सी",
    "कौनसा",
    "कौनसी",
    "kaun sa",
    "kaun si",
    "kaunsa",
    "kaunsi",
    "kon sa",
    "konsa",
    "कोणता",
    "कोणतं",
    "எந்த",
    "என்ன",
    "endha",
    "entha",
    "enna",
    "ఏ",
    "ఏది",
    "ye",
    "ಯಾವ",
    "yaava",
    "yava",
    "ഏത്",
    "eth",
    "ethu",
    "কোন",
    "kon",
    "કયું",
    "કઈ",
    "kayu",
    "ਕਿਹੜਾ",
    "ਕਿਹੜੀ",
    "kihda",
];

/// "Are you using", "do you use", "are you" and "is this".
pub(crate) const DO_YOU: &[&str] = &[
    "करते हो",
    "करते हैं",
    "कर रहे हो",
    "कर रहे हैं",
    "करता है",
    "हो",
    "है",
    "karte ho",
    "karte hain",
    "kar rahe ho",
    "kar rahe hain",
    "karta hai",
    "ho",
    "hai",
    "करतोस",
    "करता",
    "பண்ற",
    "பண்றே",
    "பண்றீங்க",
    "பண்ணுற",
    "பண்ணுறீங்க",
    "செய்கிறாய்",
    "panra",
    "panre",
    "panreenga",
    "pandra",
    "pandre",
    "pandreenga",
    "చేస్తున్నావ్",
    "చేస్తున్నావు",
    "చేస్తున్నారు",
    "chestunnav",
    "chestunnaru",
    "ಮಾಡ್ತೀಯ",
    "ಮಾಡ್ತಿದ್ದೀಯ",
    "ಮಾಡ್ತೀರ",
    "maadtiya",
    "madtiya",
    "ചെയ്യുന്നത്",
    "ചെയ്യുന്നു",
    "cheyyunnathu",
    "করছ",
    "করছো",
    "করছেন",
    "করো",
    "korcho",
    "korchen",
    "કરો છો",
    "કરે છે",
    "karo chho",
    "ਕਰਦੇ ਹੋ",
    "ਕਰ ਰਹੇ ਹੋ",
];

/// The order without "from now on" before it.
pub(crate) fn without_from_now_on(text: &str) -> &str {
    let text = text.trim_start();
    let order = |said: &&str| {
        let rest = text
            .get(..said.len())
            .filter(|it| it.to_lowercase() == **said);
        rest.and_then(|_| text[said.len()..].strip_prefix(' '))
    };
    FROM_NOW_ON.iter().find_map(order).unwrap_or(text)
}

/// Whether it is the question which AI openctrl uses, and nothing more.
pub(crate) fn asks_which_ai(text: &str) -> bool {
    let words = text.split_whitespace().map(without_marks);
    let words: Vec<_> = words.map(str::to_lowercase).collect();
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let rest = without_first(&words, YOU).unwrap_or(&words);
    let Some([ai, rest @ ..]) = without_first(rest, WHICH) else {
        return false;
    };
    let says_you = rest.len() < words.len() - 1 && YOU.contains(&words[0]);
    let uses = rest
        .strip_prefix(&["use"])
        .or_else(|| rest.strip_prefix(&["यूज़"]));
    let rest = match uses {
        Some(rest) => rest,
        // "तुम कौन सा model हो". Without the "you", it may be about the phone in the picture.
        None if says_you => rest,
        None => return false,
    };
    ["ai", "एआई", "model", "मॉडल"].contains(ai) && without_first(rest, DO_YOU) == Some(&[])
}

/// What comes behind one of these, which can have several words. The longest one counts.
fn without_first<'a, 'b>(words: &'a [&'b str], all: &[&str]) -> Option<&'a [&'b str]> {
    let begins = |said: &&&str| {
        let mut words = words.iter();
        said.split(' ').all(|word| words.next() == Some(&word))
    };
    let length = |said: &&str| said.split(' ').count();
    let longest = all.iter().filter(begins).map(length).max()?;
    Some(&words[longest..])
}
