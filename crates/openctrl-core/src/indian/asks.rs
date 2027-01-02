//! Questions of the AI in Hindi, Tamil and the other languages of India. "Shall I send it?" wants a yes, "what shall I write?" does
//! not.

use super::{SHORT, STOP, is, orders};
use crate::short::Short;

const ASKS: &[&str] = &[
    "कौन",
    "कौनसा",
    "कौनसी",
    "कब",
    "कहाँ",
    "कहां",
    "कितना",
    "कितने",
    "कितनी",
    "कैसे",
    "कैसा",
    "किस",
    "किसे",
    "किसको",
    "किसका",
    "किसके",
    "किसकी",
    "किससे",
    "किसमें",
    "किसपर",
    "किन",
    "किनको",
    "किन्हें",
    "किधर",
    "कौनसे",
    "क्यों",
    "kaun",
    "kaunsa",
    "kaunsi",
    "kab",
    "kahan",
    "kitna",
    "kitne",
    "kitni",
    "kaise",
    "kis",
    "kise",
    "kisko",
    "kiska",
    "kiske",
    "kiski",
    "kisse",
    "kismein",
    "kin",
    "kinko",
    "kinhe",
    "kidhar",
    "kaunse",
    "kyon",
    "என்ன",
    "எது",
    "எதை",
    "எந்த",
    "யார்",
    "யாரை",
    "யாருக்கு",
    "யாரோட",
    "யாரிடம்",
    "யார்கிட்ட",
    "எப்போ",
    "எப்போது",
    "எப்படி",
    "எங்க",
    "எங்கே",
    "எவ்வளவு",
    "எத்தனை",
    "ஏன்",
    "enna",
    "edhu",
    "endha",
    "yaar",
    "yaarukku",
    "yaaroda",
    "yaarkitta",
    "eppo",
    "eppadi",
    "enga",
    "evlo",
    "evvalavu",
    "ethana",
];
/// The same in the other languages. Words that are only the sign of a question as well, such as "কি", are not among them.
const ELSEWHERE: &str = "\
    कोण कोणता कोणती कोणते कोणत्या कोणाला कोणाचा कोणाची काय कधी कुठे कुठल्या किती \
    কোন কোনটা কোনটি কে কাকে কার কাদের কী কখন কবে কোথায় কত কতগুলো কয়টা \
    કોણ કયો કઈ કયું કયા કોને કોનું કોના ક્યારે ક્યાં કેટલા કેટલું કેટલી \
    ਕੌਣ ਕਿਹੜਾ ਕਿਹੜੀ ਕਿਹੜੇ ਕਿਸ ਕਿਸਨੂੰ ਕਿਸਦਾ ਕਦੋਂ ਕਿੱਥੇ ਕਿੰਨਾ ਕਿੰਨੇ ਕਿੰਨੀ \
    କିଏ କେଉଁ କାହାକୁ କାହାର କେବେ କେଉଁଠି କେଉଁଠାରେ କେତେ \
    ఏ ఏది ఏమి ఏమిటి ఏంటి ఎవరు ఎవరికి ఎవరి ఎప్పుడు ఎక్కడ ఎంత ఎన్ని ఎలా \
    ಯಾವ ಯಾವುದು ಏನು ಯಾರು ಯಾರಿಗೆ ಯಾರ ಯಾವಾಗ ಎಲ್ಲಿ ಎಷ್ಟು ಹೇಗೆ \
    ഏത് ഏതു എന്ത് എന്താണ് ആര് ആരാണ് ആരെ ആർക്ക് എപ്പോൾ എപ്പോഴാണ് എവിടെ എത്ര എങ്ങനെ \
    کون کونسا کونسی کس کسے کسکو کب کہاں کتنا کتنے کتنی کیسے";
const OR: &[&str] = &["या", "ya", "அல்லது", "இல்ல", "alladhu", "illa"];
const OR_ELSEWHERE: &str = "किंवा অথবা নাকি અથવા ਜਾਂ କିମ୍ବା లేదా ಅಥವಾ അല്ലെങ്കിൽ അഥവാ یا";
/// Such as "shall I send it or not".
const OR_NOT: &[&str] = &["नहीं", "nahi", "nahin", "வேண்டாமா", "vendama", "vendaama"];
/// "What", or only the sign of a question: "क्या मैं …" is "shall I …".
const KYA: &[&str] = &["क्या", "kya", "શું", "ਕੀ", "کیا"];
/// "I", "you" and "this" behind it make it such a sign.
const ME: &[&str] = &["मैं", "हम", "main", "mai", "hum", "હું", "ਮੈਂ", "میں", "ہم"];
const YOU_OR_THIS: &str = "आप तुम तू यह ये इसे इसको इस वह वो उसे उसको aap tum yeh ye ise isko yah woh usko તમે આ ਤੁਸੀਂ ਇਹ ਇਸਨੂੰ آپ تم یہ اسے";
/// "क्या कहानी ठीक है" is "is the story good".
const GOOD: &str =
    "ठीक सही अच्छा अच्छी अच्छे पसंद तैयार theek thik sahi accha acchi pasand taiyar ਠੀਕ ٹھیک صحیح";

/// To put a text somewhere, and to show or change it first. An AI says the English word in all of these languages.
const PUTS: &str = "पेस्ट चिपका चिपकाऊँ चिपकाऊं चिपकाओ পেস্ট પેસ્ટ ਪੇਸਟ ପେଷ୍ଟ பேஸ்ட் ஒட்ட ஒட்டு ஒட்டவா ஒட்டட்டுமா పేస్ట్ ಪೇಸ್ಟ್ പേസ്റ്റ് پیسٹ";
const WAYS: &str = "दिखाओ दिखा दिखाऊँ दिखाइए बदलो बदल बदलाव बदलें लिखो लिख लिखें जोड़ो जोड़ dikhao dikha badlo badal likho likh \
                    காட்டு காட்டுங்க மாற்று மாற்றவும் மாத்து எழுது சேர் kaattu maathu ezhuthu చూపించు మార్చు ತೋರಿಸು ಬದಲಿಸು \
                    കാണിക്കൂ മാറ്റൂ দেখাও বদলাও બતાવો બદલો ਦਿਖਾਓ ਬਦਲੋ दाखवा बदला دکھاؤ بدلو";
/// Where a text can go: into a new one, into this one
const DOCUMENTS: &str = "दस्तावेज़ दस्तावेज डॉक्यूमेंट डॉक्युमेंट document ஆவணம் ஆவணத்தில் ஆவணத்துல டாக்குமெண்ட் டாக்குமென்ட் \
                         டாக்குமெண்ட்ல டாக்குமெண்டில் డాక్యుమెంట్ ಡಾಕ್ಯುಮೆಂಟ್ ഡോക്യുമെന്റ് \
                         ডকুমেন্ট নথি દસ્તાવેજ ਦਸਤਾਵੇਜ਼ دستاویز";
const FILES: &str = "फ़ाइल फाइल फ़ोल्डर फोल्डर ऐप एप file folder app ஃபைல் ஃபோல்டர் ஃபைலுக்கு ஆப் ஆப்ல";
const WHERE: &str = "कहाँ कहां किधर kahan kahaan kidhar எங்க எங்கே enga enge ఎక్కడ ಎಲ್ಲಿ എവിടെ কোথায় कुठे ક્યાં ਕਿੱਥੇ \
                     କେଉଁଠି କେଉଁଠାରେ کہاں";
const WHICH: &str =
    "किस कौन कौनसा कौनसी कौनसे kis kaun kaunsa kaunse எந்த endha ఏ ಯಾವ ഏത് কোন कोणत्या કયા ਕਿਹੜੇ କେଉଁ کس";
/// "Shall I write", "shall I put": what is done with a text that has no place yet
const SHALL_I_PUT: &str = "लिखूँ लिखूं लिखना रखूँ रखूं रखना डालूँ डालूं डालना likhun likhoon likhna rakhun rakhoon rakhna daalun \
                           dalun எழுதட்டும் எழுதணும் எழுதட்டுமா எழுதவா போடட்டும் போடணும் வைக்கட்டும் வைக்கணும் \
                           ezhuthattum podattum vaikkattum రాయాలి రాయను పెట్టాలి ಬರೆಯಲಿ ಹಾಕಲಿ എഴുതണം ഇടണം লিখব রাখব लिहू ठेवू \
                           લખું મૂકું ਲਿਖਾਂ ਰੱਖਾਂ ଲେଖିବି لکھوں رکھوں";
const NAME: &str = "नाम naam பெயர் பேர் பெயரை peyar";
/// "What shall I do" in two words
const WHAT: &str = "क्या kya என்ன enna ఏమి ఏం ಏನು എന്ത് কী काय શું ਕੀ کیا";
const SHALL_I_DO: &str = "करूँ करूं करें करना karun karoon karna பண்ணட்டும் பண்ணணும் பண்ணலாம் செய்யட்டும் செய்யணும் \
                          pannattum pannanum seyyattum చేయాలి చేయను ಮಾಡಲಿ ചെയ്യണം করব करू કરું ਕਰਾਂ کروں";
/// "How did you like it", "how is it" in two words
const HOW: &str = "कैसा कैसी कैसे kaisa kaisi kaise எப்படி eppadi ఎలా ಹೇಗೆ എങ്ങനെ";
const IS_IT: &str =
    "लगा लगी लगे है हैं रहेगा रहेगी laga lagi lage hai இருக்கு இருக்கிறது இருக்குது irukku ఉంది ಇದೆ ഉണ്ട്";
const YOU: &str = "आप तुम aap tum நீங்க நீங்கள் neenga మీరు ನೀವು നിങ്ങൾ আপনি तुम्ही તમે ਤੁਸੀਂ آپ";
/// "Who", "to whom" and "when", which have an answer whatever can be chosen
const WHO: &str = "कौन किसे किसको किसका किसके किसकी किससे कब kaun kise kisko kiska kiske kiski kisse kab யார் யாரை யாருக்கு \
                   யாரோட யாரிடம் யார்கிட்ட எப்போ எப்போது yaar yaarukku yaarkitta eppo";
/// What nobody but the person has
const SECRETS: &str = "पासवर्ड ओटीपी पिन फिंगरप्रिंट பாஸ்வேர்ட் பாஸ்வேர்டு கடவுச்சொல் ஓடிபி கைரேகை ఓటీపీ ಒಟಿಪಿ ഒടിപി ওটিপি ઓટીપી ਓਟੀਪੀ";
const YOUR: &str = "अपने अपना आपके आपका apne apna aapke உங்க உங்கள் unga ungal";
const DEVICES: &str =
    "फ़ोन फोन मोबाइल बैंक phone mobile bank ஃபோன்ல ஃபோனில் ஃபோன் போன்ல போனில் மொபைல்ல மொபைலில் phonela";
/// "Can you tell me the number"
const TO_ME: &str = "मुझे mujhe எனக்கு என்கிட்ட என்னிடம் enakku";
const TELLS: &str = "बता बताओ बताइए बताएं बताएँ दे दें दीजिए bata batao bataiye de dijiye சொல்லு சொல்லுங்க சொல்லுங்கள் சொல்ல \
                     சொல்லவும் sollu sollunga solla";
const IF: &str = "अगर यदि agar yadi";
/// "What next", "go on"
const GOES_ON: &str =
    "आगे aage अगला अगली அடுத்து அடுத்தது தொடரட்டுமா தொடரவா aduthu తర్వాత ಮುಂದೆ അടുത്തത് এরপর આગળ ਅੱਗੇ पुढे آگے";
const REST: &str =
    "बाकी बाक़ी बची baaki baki மீதி மீதிய மீதியை meedhi మిగతా ಉಳಿದ ബാക്കി বাকি બાકી ਬਾਕੀ बाकीचे باقی";
const STORY: &str = "कहानी कहानियाँ कविता निबंध kahani kavita গল্প કવિતા વાર્તા ਕਹਾਣੀ ਕਵਿਤਾ କାହାଣୀ கதை கதையை கதைக்கு கவிதை \
                     kadhai kavithai కథ కవిత ಕಥೆ ಕವನ കഥ കവിത गोष्ट कथा کہانی نظم";
/// How a text is to be: its style, its length, its title
const LOOKS: &str = "शैली स्टाइल अंदाज़ लहजा लंबा लंबी लंबे शीर्षक शब्द शब्दों style lamba lambi lambe ஸ்டைல் நடை நீளம் நீளமா \
                     நீளமாக தலைப்பு வார்த்தை வார்த்தைகள் neelam శైలి పొడవు శీర్షిక పదాలు ಶೈಲಿ ಉದ್ದ ಶೀರ್ಷಿಕೆ ശൈലി നീളം തലക്കെട്ട് \
                     স্টাইল দৈর্ঘ্য শিরোনাম શૈલી લંબાઈ શીર્ષક ਸ਼ੈਲੀ ਲੰਬਾਈ ਸਿਰਲੇਖ लांबी शीर्षक انداز لمبی لمبا عنوان";
/// "Shall I do it" at the end, in Latin letters
const SHALL_I: &[&str] = &["doon", "dun", "du", "karun", "karoon", "bhejun", "bhejoon"];

fn is_in(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|it| it == word)
}

fn has(words: &[&str], list: &str) -> bool {
    words.iter().any(|word| is_in(list, word))
}

/// Whether a word of the first list stands right before one of the second.
fn has_pair(words: &[&str], first: &str, second: &str) -> bool {
    let is_pair = |pair: &[&str]| is_in(first, pair[0]) && is_in(second, pair[1]);
    words.windows(2).any(is_pair)
}

/// Whether they ask for something that only the person knows.
pub fn asks_for_something(words: &[&str]) -> bool {
    let is_sign = words
        .get(1)
        .is_some_and(|next| is(ME, next) || is_in(YOU_OR_THIS, next))
        || has(words, GOOD);
    let is_what = |(at, word): (usize, &&str)| {
        is(ASKS, word) || is_in(ELSEWHERE, word) || is(KYA, word) && !(at == 0 && is_sign)
    };
    words.iter().enumerate().any(is_what)
}

/// "To Sam or to Kim", but neither "or not" nor "or show it first", and not "or would you like to see it first".
pub fn is_one_of_two(words: &[&str]) -> bool {
    let is_or = |word: &&str| is(OR, word) || is_in(OR_ELSEWHERE, word);
    let Some(at) = words.iter().rposition(is_or) else {
        return false;
    };
    let other = &words[at + 1..];
    let refuses = || other.iter().any(|word| is(OR_NOT, word));
    let is_a_sentence = || other.len() > 2 && is_in(YOU, other[0]);
    let is_something = !other.is_empty() && !refuses() && !is_a_sentence();
    at > 0 && is_something && !says_yes_or_no(other) && !is_a_way(other)
}

/// "Can you tell me the order number", but not "tell me if I should send it"
pub fn wants_to_hear(words: &[&str]) -> bool {
    has(words, TO_ME) && has(words, TELLS) && !has(words, IF) && !words.iter().any(|it| shall_i(it))
}

/// Whether it is about putting a text somewhere.
pub fn puts_a_text(words: &[&str]) -> bool {
    has(words, PUTS)
}

/// "Where shall I write it", "in which document shall I put it", but not "to whom shall I write it".
pub fn asks_for_a_place(words: &[&str]) -> bool {
    let is_which = || has(words, WHICH) && (has(words, DOCUMENTS) || has(words, FILES));
    has(words, SHALL_I_PUT) && (has(words, WHERE) || is_which())
}

/// "What name shall I give the document"
pub fn asks_for_a_file_name(words: &[&str]) -> bool {
    has(words, NAME) && has(words, SHALL_I_PUT) && (has(words, DOCUMENTS) || has(words, FILES))
}

/// Whether they ask what to do next.
pub fn goes_on(words: &[&str]) -> bool {
    has(words, GOES_ON) || has_pair(words, WHAT, SHALL_I_DO)
}

/// "Shall I do the rest"
pub fn is_about_the_rest(words: &[&str]) -> bool {
    has(words, REST)
}

/// "What else shall I write"
pub fn asks_what_else(words: &[&str]) -> bool {
    has_pair(words, "और aur வேற வேறு vera", WHAT)
}

/// "How did you like it", "how is it", but not "how do you get there".
pub fn asks_for_an_opinion(words: &[&str]) -> bool {
    has_pair(words, HOW, IS_IT)
}

pub fn asks_who_or_when(words: &[&str]) -> bool {
    has(words, WHO)
}

/// A code, or something that only their hand can do on a device of theirs. Not "shall I send it to your phone".
pub fn is_theirs(words: &[&str]) -> bool {
    (has(words, SECRETS) || has_pair(words, YOUR, DEVICES)) && !wants_a_yes(words)
}

pub fn names_a_document(words: &[&str]) -> bool {
    has(words, DOCUMENTS)
}

pub fn is_about_a_story(words: &[&str]) -> bool {
    has(words, STORY)
}

/// Whether they ask how a text is to be.
pub fn is_about_its_looks(words: &[&str]) -> bool {
    has(words, LOOKS)
}

/// "किस विषय पर", "எதைப் பத்தி"
pub fn asks_for_a_topic(words: &[&str]) -> bool {
    const TOPICS: &str = "विषय टॉपिक बारे vishay topic baare தலைப்பு தலைப்புல பத்தி பற்றி patti pathi విషయం ವಿಷಯ വിഷയം বিষয় বিষয়ে વિષય ਵਿਸ਼ਾ \
                          ਵਿਸ਼ੇ موضوع";
    has(words, TOPICS)
}

/// Whether a choice is only a way to go on, such as "paste it" and "show it first".
pub fn is_a_way(choice: &[&str]) -> bool {
    [PUTS, WAYS, DOCUMENTS].iter().any(|list| has(choice, list)) || orders::is_order(choice)
}

/// Whether the words of this question only ask for a yes: "क्या मैं भेज दूँ", "அனுப்பட்டுமா".
pub fn wants_a_yes(words: &[&str]) -> bool {
    // "Or not"
    let words = match words {
        [rest @ .., or, not] if is(OR, or) && is(&["नहीं", "nahi", "nahin"], not) => rest,
        [rest @ .., "வேண்டாமா" | "vendama" | "vendaama"] => rest,
        words => words,
    };
    // Behind the verb, "क्या" is only a sign as well.
    let words = match words {
        [rest @ .., verb, kya] if is(KYA, kya) && shall_i(verb) => &words[..=rest.len()],
        words => words,
    };
    let [.., last] = words else {
        return false;
    };
    if asks_for_something(words) || words.iter().any(|word| is(OR, word)) {
        return false;
    }
    let begins = matches!(words, [kya, me, ..] if is(KYA, kya) && is(ME, me));
    begins || shall_i(last) || is_needed(words)
}

/// "भेजूँ", "அனுப்பட்டுமா" and "அனுப்பலாமா"
fn shall_i(word: &str) -> bool {
    const HINDI: [&str; 4] = ["ूँ", "ूं", "ऊँ", "ऊं"];
    const TAMIL: [&str; 6] = ["ட்டுமா", "லாமா", "ttuma", "ttumaa", "laama", "laamaa"];
    let ends = |all: &[&str]| all.iter().any(|end| word.ends_with(end));
    let am = ["हूँ", "हूं"].contains(&word);
    is(SHALL_I, word) || ends(&TAMIL) || ends(&HINDI) && !am
}

/// "அனுப்ப வேண்டுமா" is "should I send it", but "உதவி வேண்டுமா" is "do you need help".
fn is_needed(words: &[&str]) -> bool {
    let is_verb = |word: &&str| word.ends_with(|c| ('\u{b95}'..='\u{bb9}').contains(&c));
    match words {
        [.., before, "வேண்டுமா"] => is_verb(before),
        [.., "வேண்டுமா" | "வேணுமா"] => false,
        [.., last] => last.ends_with("ணுமா"),
        [] => false,
    }
}

/// Whether a choice says nothing but yes or no: "हाँ", "இல்லை, வேண்டாம்".
pub fn says_yes_or_no(choice: &[&str]) -> bool {
    /// They are also things to choose: a bus, and a dress.
    const THINGS: &[&str] = &["बस", "bas", "sari", "sare", "seri"];
    let says = |short: Short, words: &[&str]| {
        let all = words.join(" ");
        let mut lists = SHORT.iter().filter(|(it, _)| *it == short);
        !is(THINGS, &all) && lists.any(|(_, phrases)| phrases.contains(&all.as_str()))
    };
    let [first, rest @ ..] = choice else {
        return false;
    };
    // "हाँ, भेज दो", but not "yes, to Sam"
    let agrees = says(Short::Yes, &[first]) && orders::is_order(rest);
    let stops = is(STOP, first) && !is(THINGS, first);
    let refuses = says(Short::No, &[first]) || says(Short::No, choice);
    says(Short::Yes, choice) || agrees || refuses || stops
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_in_hindi_or_tamil_wants_a_yes_or_an_answer() {
        let is = |text: &str| {
            let words = crate::spoken::plain_words(text);
            wants_a_yes(&words.iter().map(String::as_str).collect::<Vec<_>>())
        };
        for question in [
            "क्या मैं इसे भेज दूँ?",
            "Kya main ise bhej doon?",
            "क्या मैं इसे भेज सकता हूँ?",
            "मेल भेज दूँ?",
            "किसी को मेल भेज दूँ?",
            "इसे भेजूँ या नहीं?",
            "मेल भेज दूँ क्या?",
            "அனுப்பட்டுமா?",
            "Mail anuppattuma?",
            "இதை அனுப்பலாமா?",
            "இதை அனுப்பணுமா?",
            "இதை அனுப்ப வேண்டுமா?",
            "அனுப்பட்டுமா வேண்டாமா?",
        ] {
            assert!(is(question), "{question}");
        }
        for question in [
            "क्या लिखूँ?",
            "क्या नाम रखूँ?",
            "Subject क्या रखूँ?",
            "किस Sam को भेजूँ?",
            "टिकट किसके नाम पर बुक करूँ?",
            "Ticket kiske naam par book karun?",
            "किससे पूछूँ?",
            "Kiski file bhejun?",
            "किनको भेजूँ?",
            "यह कौनसे folder में रखूँ?",
            "யாரோட பேர்ல புக் பண்ணட்டுமா?",
            "क्या मैं Sam को भेजूँ या Kim को?",
            "Subject என்ன போடட்டுமா?",
            "யாருக்கு அனுப்பட்டுமா?",
            "Samக்கு அனுப்பட்டுமா அல்லது Kimக்கு அனுப்பட்டுமா?",
            "உங்களுக்கு உதவி வேண்டுமா?",
            "உதவி வேணுமா?",
            "मैं तैयार हूँ",
            "The bus?",
            "",
        ] {
            assert!(!is(question), "{question}");
        }
    }
}
