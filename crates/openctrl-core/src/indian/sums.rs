//! How people ask for a sum in Hindi and Tamil: "2450 का 18 प्रतिशत कितना है", "12 உம் 30 உம் கூட்டு". The numbers are in digits.
//! [`crate::sum`] puts the words together.

use super::everyday::normal;

/// What each word says, or a few together. In no row stands a word of another one.
const SAID: &[(&str, &[&str])] = &[
    (
        "%",
        &[
            "percent",
            "प्रतिशत",
            "परसेंट",
            "पर्सेंट",
            "फीसदी",
            "fisadi",
            "சதவீதம்",
            "சதவிகிதம்",
            "சதவிதம்",
            "பர்சென்ட்",
            "பர்சண்ட்",
        ],
    ),
    ("+", &["plus", "प्लस", "जमा", "jama", "பிளஸ்", "ப்ளஸ்", "கூட்டல்"]),
    ("-", &["minus", "माइनस", "மைனஸ்", "கழித்தல்"]),
    ("*", &["गुणा", "guna", "பெருக்கல்"]),
    ("of", &["का", "के", "की", "ka", "ke", "ki"]),
    (
        "at",
        &["में", "mein", "me", "ல்", "ல", "இல்", "லே", "la", "le", "il"],
    ),
    ("to", &["को", "ko", "ஐ", "ai"]),
    ("by", &["से", "se", "ஆல்", "ஆல", "aal", "ala"]),
    (
        "from",
        &[
            "में से",
            "mein se",
            "me se",
            "இல் இருந்து",
            "ல் இருந்து",
            "ல இருந்து",
            "லிருந்து",
            "இலிருந்து",
            "la irundhu",
            "la irundu",
            "lerundhu",
        ],
    ),
    (
        "and",
        &["और", "aur", "உம்", "ம்", "ஐயும்", "யும்", "um", "மற்றும்"],
    ),
    (
        "add",
        &[
            "जोड़ो",
            "जोड़ दो",
            "जोड़िए",
            "जोड़ दीजिए",
            "जोड़",
            "jodo",
            "jod do",
            "jodiye",
            "கூட்டு",
            "கூட்டுங்க",
            "கூட்டுங்கள்",
            "koottu",
            "kootu",
            "koottunga",
            "add करो",
            "add कर दो",
            "add karo",
            "add kar do",
            "add பண்ணு",
            "add pannu",
            "total",
            "टोटल",
            "योग",
            "மொத்தம்",
            "motham",
        ],
    ),
    (
        "subtract",
        &[
            "घटाओ",
            "घटा दो",
            "घटाइए",
            "ghatao",
            "ghata do",
            "கழி",
            "கழிங்க",
            "கழியுங்கள்",
            "kazhi",
            "kazhinga",
            "minus करो",
            "minus karo",
            "minus பண்ணு",
            "minus pannu",
        ],
    ),
    (
        "multiply",
        &[
            "गुणा करो",
            "गुणा कर दो",
            "guna karo",
            "பெருக்கு",
            "பெருக்குங்க",
            "perukku",
            "perukkunga",
            "multiply करो",
            "multiply karo",
            "multiply பண்ணு",
            "multiply pannu",
        ],
    ),
    (
        "divide",
        &[
            "भाग दो",
            "भाग करो",
            "bhaag do",
            "bhag do",
            "வகு",
            "வகுங்க",
            "vagu",
            "vagunga",
            "divide करो",
            "divide karo",
            "divide பண்ணு",
            "divide pannu",
        ],
    ),
    (
        "half",
        &["आधा", "aadha", "adha", "பாதி", "paathi", "paadhi", "padhi"],
    ),
    (
        "asks",
        &[
            "कितना है",
            "कितना होता है",
            "कितना होगा",
            "कितना हुआ",
            "कितने होते हैं",
            "कितने हुए",
            "कितना",
            "क्या है",
            "क्या होगा",
            "बताओ",
            "बता दो",
            "निकालो",
            "kitna hai",
            "kitna hota hai",
            "kitna hoga",
            "kitna hua",
            "kitna",
            "kya hai",
            "batao",
            "bata do",
            "எவ்வளவு",
            "எவ்வளவு ஆகும்",
            "எவ்வளவு வரும்",
            "எவ்ளோ",
            "எவ்ளோ வரும்",
            "என்ன",
            "சொல்லு",
            "சொல்லுங்க",
            "evvalavu",
            "evlo",
            "evlo varum",
            "enna",
            "sollu",
        ],
    ),
];

const MOST_WORDS: usize = 3;

/// What the first of these words say, and how many they are. The longest form counts.
pub(crate) fn first_of(words: &[&str]) -> Option<(&'static str, usize)> {
    (1..=MOST_WORDS).rev().find_map(|length| {
        let said: Vec<_> = words.get(..length)?.iter().map(|it| normal(it)).collect();
        let said = said.join(" ");
        let is_it = |form: &&str| form.split(' ').map(normal).collect::<Vec<_>>().join(" ") == said;
        let (name, _) = SAID.iter().find(|(_, forms)| forms.iter().any(is_it))?;
        Some((*name, length))
    })
}

#[cfg(test)]
mod tests {
    use crate::command::{Meaning, understand};

    fn answers(text: &str) -> Option<String> {
        match understand(text, &[]) {
            Meaning::Sum(sum) => sum.answer(Some("de-DE")),
            _ => None,
        }
    }

    #[test]
    fn a_sum_in_hindi_and_tamil_needs_no_ai() {
        for (text, answer) in [
            ("2,450 का 18 प्रतिशत कितना है?", "18% of 2,450 = 441"),
            ("2450 ka 18 percent kitna hota hai", "18% of 2450 = 441"),
            ("60 का 15% बताओ", "15% of 60 = 9"),
            ("15 प्रतिशत 60 का", "15% of 60 = 9"),
            ("12 और 30 जोड़ो", "12 + 30 = 42"),
            ("12 aur 30 jod do", "12 + 30 = 42"),
            ("12, 30 और 8 जोड़ दो", "12 + 30 + 8 = 50"),
            ("12 में 30 जोड़ो", "12 + 30 = 42"),
            ("20 में से 5 घटाओ", "20 - 5 = 15"),
            ("20 mein se 5 ghata do", "20 - 5 = 15"),
            ("90 का आधा", "90 ÷ 2 = 45"),
            ("90 ka aadha kitna hai", "90 ÷ 2 = 45"),
            ("6 को 7 से गुणा करो", "6 × 7 = 42"),
            ("90 को 4 से भाग दो", "90 ÷ 4 = 22.5"),
            ("12 + 30 कितना होता है", "12 + 30 = 42"),
            ("12 प्लस 30 कितना होगा", "12 + 30 = 42"),
            ("१२ + ३० कितना है", "12 + 30 = 42"),
            ("1,00,000 और 50,000 जोड़ो", "1,00,000 + 50,000 = 1,50,000"),
            ("2450ல 18 சதவீதம் எவ்வளவு", "18% of 2450 = 441"),
            ("2,450-ல் 18 percent எவ்வளவு?", "18% of 2,450 = 441"),
            ("2450 la 18 percent evlo", "18% of 2450 = 441"),
            ("12 உம் 30 உம் கூட்டு", "12 + 30 = 42"),
            ("12-ஐயும் 30-ஐயும் கூட்டுங்க", "12 + 30 = 42"),
            ("12um 30um koottu", "12 + 30 = 42"),
            ("20 ல இருந்து 5 கழி", "20 - 5 = 15"),
            ("20-லிருந்து 5 கழிங்க", "20 - 5 = 15"),
            ("90ல பாதி எவ்வளவு", "90 ÷ 2 = 45"),
            ("6ஐ 7ஆல் பெருக்கு", "6 × 7 = 42"),
            ("90ஐ 4ஆல் வகு", "90 ÷ 4 = 22.5"),
            ("12 + 30 எவ்வளவு", "12 + 30 = 42"),
            ("12 और 30 add करो", "12 + 30 = 42"),
            ("12 और 30 का जोड़ कितना है", "12 + 30 = 42"),
            ("12 aur 30 ka total", "12 + 30 = 42"),
            ("12 um 30 um motham evlo", "12 + 30 = 42"),
            ("20 में से 5 minus करो", "20 - 5 = 15"),
            ("90-ஐ 4-ஆல் divide பண்ணு", "90 ÷ 4 = 22.5"),
            ("12 கூட்டல் 30 என்ன", "12 + 30 = 42"),
        ] {
            assert_eq!(answers(text).as_deref(), Some(answer), "{text}");
        }
    }

    #[test]
    fn what_only_looks_like_a_sum_is_for_the_ai() {
        for text in [
            "calculator में 12 और 30 जोड़ो",
            "12 और 30 मत जोड़ो",
            "2,45 और 3 जोड़ो",
            "12 और 30 add मत करो",
            "list में 30 add करो",
            "12 और 30",
            "list में 12 और 30 जोड़ो",
            "30 रुपये जोड़ो",
            "30 जोड़ो",
            "12 और 30 तारीख",
            "कितना है",
            "2450 का 18",
            "18 प्रतिशत छूट कितनी है",
            "इसका 18 प्रतिशत कितना है",
            "आधा",
            "90 का आधा करके भेजो",
            "12 से 30",
            "3 बजे से 4 बजे",
            "12-30 कितने लोग",
            "12 उम्र 30",
            "கால்குலேட்டர்ல 12 உம் 30 உம் கூட்டு",
            "12 உம் 30 உம் கூட்டாத",
            "12 பேர் 30 பேர் எவ்வளவு",
            "18 சதவீதம் தள்ளுபடி எவ்வளவு",
            "சத்தம் 30 கூட்டு",
            "பாதி எவ்வளவு",
            "2 plus 3 गुणा 4 कितना है",
        ] {
            assert_eq!(answers(text), None, "{text}");
        }
    }
}
