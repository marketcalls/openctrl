//! In which language and letters somebody made a request, so that the AI answers in the same. It forgets that easily when it has
//! worked in English apps for a while, above all for languages of India in Latin letters.

/// Words that only one of these languages has, in Latin letters as people type them and as the speech to text writes them. None
/// of them is English.
const TELLS: &[(&str, &str)] = &[
    (
        "Tamil",
        "podu podunga pannu pannunga panniru pannidu paattu padam enna evlo evvalavu iruku irukku irukka venum venam vendam \
         konjam paaru sollu sollunga inniku innaiku naalaiku nalaiku naan ennoda enaku enakku unaku anuppu niruthu thira \
         keezha mela vechidu veyi kaatu kaattu edhu yaaru eppo epdi eppadi ippo apram appuram pesu ezhudhu ezhudhi kudu \
         kooptu adutha romba nalla illaya thaan pogum poganum",
    ),
    (
        "Hindi",
        "karo kardo karna kijiye lagao lagado bajao chalao kholo kholiye dikhao dikha batao mujhe mera meri mere hai hain \
         kya kyun kaise kaisa kitna kitni kitne kahan kaun abhi nahi nahin chahiye thoda wala wali gaana gana bhejo \
         likho likh padho hatao rakho rakh raha rahi rahe bhai yaar accha achha suno ruko",
    ),
    (
        "Telugu",
        "cheyyi cheyi cheyandi pettu pettandi ekkada enti emiti enta entha undi unnayi naaku naku naa kavali kaavali \
         chupinchu chudu cheppu oka vaddu ledu paata patalu ippudu repu evaru enduku mooseyi pampu",
    ),
    (
        "Kannada",
        "maadu madu maadi haaku haadu yaake beku beda nanna nanage hege yaavudu eshtu ellide thegi tegi yaaru \
         ivattu naale swalpa illi kelsu kaluhisu",
    ),
    (
        "Malayalam",
        "cheyyu cheyy cheyyamo ente enikku entha enthanu ethra aanu njan venam venda nokku nokk kaanikku parayu \
         nirthu mathi ippo innu naale evide engane thurakku ayakku paattukal idu kodukku",
    ),
    (
        "Bengali",
        "koro korun chalao bolo bolun dekhao amar amake ache achhe kothay koto kobe gaan khule pathao likhe dao \
         ekta bondho ekhon",
    ),
    (
        "Marathi",
        "kara karaa laav aahe ahe mala majha majhe majhi kasa kashi kiti kuthe dakhav dakhva thev ughad sanga aani nako \
         pahije pathav gaana",
    ),
    (
        "Gujarati",
        "chhe che karo vagado maru mari maro ketla ketlu kem kyare kya batavo kholo nakho mokli shu nathi joie",
    ),
    (
        "Punjabi",
        "karo lao dasso mainu mera kithe kinna kinni kiven hega haigi vekhao",
    ),
];

/// The letters of one language, or of several that share them.
const LETTERS: &[(std::ops::RangeInclusive<char>, &str)] = &[
    ('\u{0900}'..='\u{097f}', "Devanagari"),
    ('\u{0980}'..='\u{09ff}', "Bengali"),
    ('\u{0a00}'..='\u{0a7f}', "Punjabi"),
    ('\u{0a80}'..='\u{0aff}', "Gujarati"),
    ('\u{0b00}'..='\u{0b7f}', "Odia"),
    ('\u{0b80}'..='\u{0bff}', "Tamil"),
    ('\u{0c00}'..='\u{0c7f}', "Telugu"),
    ('\u{0c80}'..='\u{0cff}', "Kannada"),
    ('\u{0d00}'..='\u{0d7f}', "Malayalam"),
];

/// For the AI, beside the request. Nothing if the rules are enough.
pub fn remark(words: &str) -> Option<String> {
    let language = of(words)?;
    Some(format!(
        "\n(I speak {language}. Whatever you tell me, ask me and end with has to be the same, the last words too. What you write \
         for others or into an app stays as I asked for it.)"
    ))
}

/// Whether these words are in one of them, also if many English ones stand between.
pub fn is_spoken(words: &str) -> bool {
    of(words).is_some()
}

/// Such as "Tamil in Latin letters".
fn of(words: &str) -> Option<String> {
    if let Some(letters) = letters(words) {
        return Some(match letters {
            // Hindi, Marathi, Nepali and others are written in them.
            "Devanagari" => "the language of these words, in Devanagari letters".into(),
            language => format!("{language}, in its own letters"),
        });
    }
    let words: Vec<_> = words
        .split(|letter: char| !letter.is_alphanumeric())
        .map(str::to_lowercase)
        .collect();
    let count = |tells: &str| {
        let is_told = |word: &&String| tells.split_whitespace().any(|tell| tell == word.as_str());
        words.iter().filter(is_told).count()
    };
    let mut found: Vec<_> = TELLS
        .iter()
        .map(|(language, tells)| (count(tells), *language))
        .filter(|(count, _)| *count > 0)
        .collect();
    found.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    match found[..] {
        [] => None,
        [(first, language), ..] if found.get(1).is_none_or(|(second, _)| *second < first) => {
            Some(format!("{language}, in Latin letters"))
        }
        // Neighbours share many words. The AI sees which one it is.
        _ => Some("the language of these words, in Latin letters".into()),
    }
}

/// Those of the first word that has any. Whoever mixes two languages builds the sentence in the one with the endings.
fn letters(words: &str) -> Option<&'static str> {
    words.chars().find_map(|letter| {
        let mut all = LETTERS.iter();
        all.find_map(|(letters, name)| letters.contains(&letter).then_some(*name))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_tells_its_language_and_letters() {
        for (words, language) in [
            ("oru nalla paattu podu", "Tamil, in Latin letters"),
            ("volume konjam kammi pannu", "Tamil, in Latin letters"),
            ("ek accha gaana lagao", "Hindi, in Latin letters"),
            ("next song pettu", "Telugu, in Latin letters"),
            ("volume jaasti maadu", "Kannada, in Latin letters"),
            ("ithu onnu nokk", "Malayalam, in Latin letters"),
            ("ஒரு பாட்டு போடு", "Tamil, in its own letters"),
            ("volume 30-க்கு வை", "Tamil, in its own letters"),
            ("పాట పెట్టు", "Telugu, in its own letters"),
            (
                "एक गाना लगाओ",
                "the language of these words, in Devanagari letters",
            ),
            ("karo", "the language of these words, in Latin letters"),
        ] {
            assert_eq!(of(words).as_deref(), Some(language), "{words}");
        }
    }

    #[test]
    fn english_and_everything_unknown_needs_no_remark() {
        for words in [
            "",
            "play a song",
            "open the mail from Sam and reply that I will come at five",
            "make a page in blue",
            "why is the fan so loud",
            "copy that and put it in the sheet",
            "Spiel ein Lied",
            "12 + 7",
        ] {
            assert_eq!(remark(words), None, "{words}");
        }
    }

    /// Or a plain English request would be answered in another language.
    #[test]
    fn no_tell_is_an_english_word() {
        const ENGLISH: &str = "\
            a all also am an and any are as at back be been big but by call can chat close come copy day did do does done down \
            each eat end even ever file find first for from game get give go good had has have he her here him his home how i \
            if in into is it its just keep know last left let like list long look made mail make man many may me menu more most \
            move much my name need new next no not now of off old on once one only open or other our out over page part play put \
            read right run same save say see send set she show so some song stop take talk tell than that the them then there \
            they this time to too turn two type undo up us use very volume wait want was way we well were what when where which \
            who why will with word work would write yes you your are date era ide mane para kit hero sum ten";
        for (language, tells) in TELLS {
            for tell in tells.split_whitespace() {
                let is_english = ENGLISH.split_whitespace().any(|word| word == tell);
                assert!(!is_english, "{language}: {tell}");
            }
        }
    }
}
