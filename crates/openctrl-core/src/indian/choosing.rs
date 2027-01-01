//! What people say in Hindi and Tamil while they choose an area on the screen, as the English sentence that means the same.
//!
//! Word for word, because these sentences are short: "teesri window" and "window moonu" are both the window with the number 3.

use super::{command, is, pictures, without_endings};

/// Each English word, and the words for it with a space in between. An empty one says nothing here.
const WORDS: &[(&str, &str)] = &[
    (
        "window",
        "विंडो विन्डो विंडोज खिड़की விண்டோ விண்டோவை விண்டோவ விண்டோஸ் விண்டோல ஜன்னல் ஜன்னலை சாளரம் சாளரத்தை",
    ),
    (
        "screen",
        "स्क्रीन ஸ்கிரீன் ஸ்க்ரீன் ஸ்கிரீனை ஸ்க்ரீனை திரை திரையை thirai thiraiyai",
    ),
    (
        "page",
        "पेज पन्ना पन्ने panna பக்கம் பக்கத்தை பேஜ் பேஜை pakkam pakkathai",
    ),
    (
        "area",
        "एरिया हिस्सा हिस्से भाग hissa hisse ஏரியா பகுதி பகுதியை paguthi pakuthi",
    ),
    (
        "words",
        "text शब्द शब्दों टेक्स्ट लिखा shabd டெக்ஸ்ட் எழுத்து எழுத்தை வார்த்தை வார்த்தைகள் vaarthai varthai ezhuthu",
    ),
    (
        "whole",
        "पूरा पूरी पूरे सारा सारी poora poori poore pura puri முழு முழுசா முழுவதும் muzhu mulu muzhusa",
    ),
    (
        "long",
        "लंबा लम्बा लंबी लम्बी lamba lambi நீளமான நீண்ட நீள neelamana neenda",
    ),
    ("half", "आधा आधी aadha adha aadhi பாதி paathi pathi"),
    ("corner", "कोना कोने kona kone மூலை மூலையை moolai mulai"),
    ("middle", "बीच beech நடு நடுவில் நடுவுல nadu naduvula"),
    (
        "left",
        "बायाँ बायां बाईं बाएं बाएँ बाये लेफ्ट baayan bayan baaye baayi bayen இடது இடதுபக்கம் லெஃப்ட் idathu idadhu",
    ),
    (
        "right",
        "दायाँ दायां दाईं दाएं दाएँ दाहिना दाहिने राइट daayan dayan daaye daayi dayen dahina dahine வலது வலதுபக்கம் ரைட் \
         valathu valadhu",
    ),
    ("up", "ऊपर ऊपरी upar oopar மேல் மேலே மேல mel mele mela"),
    (
        "down",
        "नीचे निचला neeche niche கீழ் கீழே கீழ keezh keezhe keela",
    ),
    (
        "bigger",
        "बड़ा बड़ी बडा bada badi பெருசா பெருசு பெரிசா பெரிதாக பெரிதா பெருசாக்கு பெரிசாக்கு பெரிதாக்கு perusa perisa \
         perusakku",
    ),
    (
        "smaller",
        "छोटा छोटी chhota chota chhoti சின்னதா சின்னது சிறுசா சிறிதாக சின்னதாக்கு சிறிதாக்கு chinnadha chinnatha \
         chinnathakku",
    ),
    (
        "wider",
        "चौड़ा चौड़ी चौडा chauda chaudi அகலமா அகலமாக அகலமாக்கு agalama akalama",
    ),
    ("narrower", "पतला संकरा patla குறுகலா ஒடுக்கமா"),
    ("more", "और ज़्यादा ज्यादा zyada jyada aur இன்னும் innum அதிகமா"),
    ("pixels", "पिक्सल पिक्सेल பிக்சல்"),
    ("from", "से se இருந்து irundhu irunthu லிருந்து"),
    ("until", "तक tak வரை வரைக்கும் varai varaikkum"),
    ("number", "नंबर नम्बर எண் நம்பர்"),
    ("pointer", "पॉइंटर पॉइन्टर कर्सर cursor பாயிண்டர் கர்சர்"),
    ("with", "साथ saath sath உடன் ஓட ஓடு சேர்த்து udan oda serthu"),
    ("without", "बिना बगैर bina இல்லாமல் இல்லாம illama illamal"),
    ("only", "सिर्फ सिर्फ़ केवल sirf மட்டும் mattum"),
    (
        "",
        "के की का को में ke ki ka ko mein वाला वाली वाले wala wali पर par ஐ யை ல la இல் ஆ ah வது vathu இந்த indha इस यह ये \
         इसको இதை idha तरफ तरफ़ taraf பக்கமா pakkama",
    ),
];

const SECOND: &str = "second seconds सेकंड सेकेंड सेकंद நொடி நொடியில் நொடில நொடிகள் செகண்ட் செகண்ட்ல விநாடி விநாடியில் nodi \
                      nodiyil nodila";
/// "In" and "after", behind the seconds.
const AFTER: &str = "में बाद mein baad me கழித்து கழிச்சு பிறகு ல la kazhichu";

/// One and the first, two and the second, and so on.
const NUMBERS: [&str; 10] = [
    "एक पहला पहली पहले ek pehla pehli pehle pahli ஒன்று ஒண்ணு ஒன்னு முதல் முதலாவது onnu mudhal muthal",
    "दो दूसरा दूसरी दूसरे do doosra doosri dusra dusri இரண்டு ரெண்டு இரண்டாவது ரெண்டாவது rendu rendavathu irandavathu",
    "तीन तीसरा तीसरी तीसरे teen teesra teesri tisri மூன்று மூணு மூன்றாவது மூணாவது moonu moonavathu moondravathu",
    "चार चौथा चौथी चौथे chaar char chautha chauthi நான்கு நாலு நான்காவது நாலாவது naalu naalavathu",
    "पाँच पांच पाँचवाँ पाँचवीं पांचवां पांचवीं paanch panch paanchvi panchvi ஐந்து அஞ்சு ஐந்தாவது அஞ்சாவது anju anjavathu \
     ainthu",
    "छह छः छठा छठी chhe chhah chhathi ஆறு ஆறாவது aaru aaravathu",
    "सात सातवाँ सातवीं saat saatvi ஏழு ஏழாவது ezhu",
    "आठ आठवाँ आठवीं aath aathvi எட்டு எட்டாவது ettu",
    "नौ नौवाँ नौवीं nau ஒன்பது ஒம்பது ombathu",
    "दस दसवाँ दसवीं das பத்து பத்தாவது pathu",
];

/// Sentences that are no such words in a row.
const WHOLE: [(&str, &str); 4] = [
    (
        "take it",
        "ठीक है|हो गया|बस यही|theek hai|thik hai|ho gaya|சரி|அவ்வளவுதான்|sari|avlothan",
    ),
    (
        "cancel",
        "रहने दो|छोड़ो|छोड़ दो|रद्द करो|मत लो|नहीं चाहिए|rehne do|chhodo|chodo|chhod do|mat lo|nahi chahiye|ரத்து|ரத்து செய்|விடு|\
         விட்டுடு|எடுக்காதே|எடுக்காத|vidu|vittudu|edukatha|edukkathe",
    ),
    (
        "undo",
        "वापस|वापस लो|वापस करो|पहले जैसा|wapas|wapas lo|wapas karo|pehle jaisa|வாபஸ்|முன்ன மாதிரி|munna mathiri",
    ),
    ("no wait", "तुरंत|अभी|रुको मत|turant|ruko mat|உடனே|udane"),
];

/// "Take", at the end.
const TAKES: &str = "लो ले लीजिए खींचो खींच lo le kheecho khinch எடு எடுங்க edu edunga";
/// "Ek photo lo" is the same as "lo".
const PHOTO: &str = "photo picture फोटो फ़ोटो पिक्चर போட்டோ படம் padam ek एक ஒரு oru yahi यही isse इसे";
/// "Do it", "make it" and "move it".
const MOVES: &str = "करो कर करिए कीजिए karo kar kariye चुनो chuno खिसकाओ khiskao बनाओ banao दिखाओ பண்ணு பண்ணுங்க pannu \
                     pannunga செய் sei ஆக்கு நகர்த்து nagarthu போ po தேர்ந்தெடு therndhedu";

/// What can be done a little.
const CHANGES: [&str; 9] = [
    "left", "right", "up", "down", "bigger", "smaller", "wider", "narrower", "more",
];

fn has(all: &str, word: &str) -> bool {
    all.split(' ').any(|it| is(&[it], word))
}

/// The same sentence in English, if every word of it is known here.
pub fn in_english(text: &str) -> Option<String> {
    let text = without_endings(&text.replace('-', " ").to_lowercase());
    let words = command(&text);
    let all = words.join(" ");
    let known = |of: &str| of.split('|').any(|it| it == all);
    if let Some((english, _)) = WHOLE.iter().find(|(_, of)| known(of)) {
        return Some((*english).into());
    }
    if let [stop, rest @ ..] = &words[..]
        && (is(super::STOP, stop) || is(&["cancel"], stop))
        && rest.iter().all(|word| does(word))
    {
        return Some("cancel".into());
    }
    let (seconds, words) = without_seconds(&words);
    let (takes, words) = without_verb(words);
    let said: Option<Vec<_>> = words.into_iter().map(english).collect();
    let mut said: Vec<_> = said?.into_iter().filter(|word| !word.is_empty()).collect();
    // Before a command it only makes it polite: "konjam window moonu". Here it can mean how much.
    let begins = text.split_whitespace().next();
    let is_little = begins.and_then(pictures::how_much) == Some("a little ");
    if is_little && said[..].iter().any(|word| CHANGES.contains(&word.as_str())) {
        said.retain(|word| word != "a little");
        said.insert(0, "a little".into());
    }
    let thing = (!said.is_empty()).then(|| in_order(said));
    let thing = match thing {
        Some(thing) => Some(thing?),
        None => None,
    };
    let wait = seconds.map(|count| format!("wait {count} seconds"));
    let take = takes.then(|| "take it".to_string());
    let all: Vec<_> = [thing, wait, take].into_iter().flatten().collect();
    (!all.is_empty()).then(|| all.join(", "))
}

fn english(word: &str) -> Option<String> {
    if let Some(much) = pictures::how_much(word).filter(|much| !much.is_empty()) {
        return Some(much.trim().into());
    }
    // An English word among the others means itself.
    let found = WORDS
        .iter()
        .find(|(english, of)| !word.is_empty() && *english == word || has(of, word));
    found
        .map(|(english, _)| (*english).into())
        .or_else(|| Some(number(word)?.to_string()))
}

fn number(word: &str) -> Option<usize> {
    let known = NUMBERS.iter().position(|of| has(of, word));
    known.map(|at| at + 1).or_else(|| word.parse().ok())
}

/// The seconds to wait, wherever they stand. People say them before the verb or at the beginning.
fn without_seconds<'a>(words: &[&'a str]) -> (Option<usize>, Vec<&'a str>) {
    let at = words.iter().position(|word| has(SECOND, word));
    if let Some(at) = at.filter(|at| *at > 0)
        && let Some(count) = number(words[at - 1])
    {
        let behind = words[at + 1..].iter();
        let behind = behind.take_while(|word| has(AFTER, word)).count();
        let rest = words[..at - 1].iter().chain(&words[at + 1 + behind..]);
        return (Some(count), rest.copied().collect());
    }
    (None, words.to_vec())
}

/// Whether the sentence ends with "take", and the words before its verb.
fn without_verb(mut words: Vec<&str>) -> (bool, Vec<&str>) {
    let mut takes = false;
    while let Some(word) = words.last() {
        if has(TAKES, word) {
            takes = true;
        } else if !does(word) && !(takes && has(PHOTO, word)) {
            break;
        }
        words.pop();
    }
    (takes, words)
}

fn does(word: &str) -> bool {
    // "Do" alone is a number.
    super::does(word) && word != "do" || has(MOVES, word)
}

/// In the order in which one says it in English.
fn in_order(mut said: Vec<String>) -> Option<String> {
    if said.iter().any(|it| it == "from") && said.iter().any(|it| it == "until") {
        // "First window from third window until".
        let numbers: Vec<_> = said.iter().filter(|it| it.parse::<u32>().is_ok()).collect();
        return match &numbers[..] {
            [first, last] => Some(format!("window {first} to window {last}")),
            _ => None,
        };
    }
    let mut take = |word: &str| {
        let at = said.iter().position(|it| it == word)?;
        Some(said.remove(at))
    };
    take("only");
    take("number");
    let whole = take("whole").or_else(|| take("long"));
    let part = take("half").or_else(|| take("corner"));
    let with = take("with").or_else(|| take("without"));
    let thing = take("window").or_else(|| take("screen"));
    let first = [with, whole, thing].into_iter().flatten();
    let mut all: Vec<_> = first.chain(said).collect();
    if let Some(part) = part {
        // The upper left one: "up" is the word for that here.
        for side in &mut all {
            match side.as_str() {
                "up" => *side = "top".into(),
                "down" => *side = "bottom".into(),
                _ => {}
            }
        }
        all.push(part);
    }
    Some(all.join(" "))
}
