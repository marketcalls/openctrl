//! What a sentence in another language says will happen. It has other forms of the words than a button: "will be deleted" beside
//! "delete".

use super::super::Sensitive;
use super::super::meaning::Kind;
use super::super::names;
use super::{QUESTIONS, find, is_joined};

/// Any word that begins like one of these counts.
const ANNOUNCED: &[(Sensitive, &str)] = &[
    (
        Sensitive::Pays,
        "bezahlt abgebucht berechnet payé débité pagará cobrará cobrado pagato addebitat betaald оплачен списан 支払 支付 구매 결제 \
         भुगतान पेमेंट पैसे পেমেন্ট টাকা ચુકવણી ਭੁਗਤਾਨ செலுத்த చెల్లించ ಪಾವತಿ പണമടയ്ക്ക",
    ),
    (
        Sensitive::Deletes,
        "gelöscht entfernt supprimé effacé eliminará eliminado borrará borrado excluído apagado eliminato cancellato verwijderd \
         usunięt silinecek raderas удален удалён удалит حذف 削除 删除 刪除 삭제 हटाई हटाए हटाया हटान हटा मिटा मिट हटव डिलीट काढून মুছে মোছা \
         કાઢી ਮਿਟਾ ਹਟਾ நீக்க அழிக்க తొలగించ తొలగిస్త ಅಳಿಸ ഇല്ലാതാക്ക ହଟା",
    ),
    (
        Sensitive::Sends,
        "gesendet verschickt envoyé enviará enviado inviato verzonden отправлен 送信 发送 發送 전송 भेजा भेजी भेजे पाठव পাঠান মেসেজ \
         મોકલ ਭੇਜ அனுப்ப పంప ಕಳುಹಿಸ അയയ്ക്ക",
    ),
];

/// With one of these it will happen. A text that has one is a sentence, also without a sign at its end.
const WILL: &str = "\
    wird, werden, sera, seront, será, serán, serão, sarà, saranno, verrà, verranno, wordt, worden, zostanie, zostaną, silinecek, akan, \
    kommer att, будет, будут, سيتم";
/// The same as the end of a word.
const WILL_IN_INDIA: &str = "\
    जाएगी जाएगा जाएंगे जाएंगी जायेगी जायेगा होगा होगी होंगे लगेंगे जाईल जातील ப்படும் బడుతుంది బడతాయి হবে যাবে થશે જશે આવશે ಲಾಗುತ್ತದೆ പ്പെടും ਜਾਵੇਗੀ ਜਾਵੇਗਾ";
const WILL_IN_ONE: &str = "されます します なります 将 將 됩니다 합니다";

/// With one of these it has happened: "wurde gelöscht".
const OVER: &str = "\
    wurde, wurden, été, ha sido, han sido, se ha, se han, è stato, è stata, sono stati, foi, foram, werd, is verwijderd, \
    zijn verwijderd, został, została, zostały, silindi, gönderildi, telah, har raderats, blev, ble, был, была, было, были, تم";
/// The same as the end of a word: "हटा दी गई है", "நீக்கப்பட்டது".
const OVER_IN_INDIA: &str = "\
    गया गयी गई गए चुका चुकी गेली गेला गेले केली केले केला ப்பட்டது ப்பட்டன விட்டது బడింది బడ్డాయి యింది হয়েছে ফেলেছে ગયું ગઈ ગયો આવ્યું આવી આવ્યો ਗਿਆ ਗਈ ਗਏ \
    ಲಾಗಿದೆ ಲಾಯಿತು ക്കി ക്കിയിരിക്കുന്നു";
/// The same anywhere in a sentence without spaces.
const OVER_IN_ONE: &str = "しました されました 済み 完了 已 了。 成功 되었습니다 했습니다 됐습니다";

/// Where a sentence ends in any of these languages.
const ENDS: [char; 9] = [
    '.', '?', '!', '\u{964}', '\u{3002}', '\u{ff1f}', '\u{ff01}', '\u{61f}', '\u{6d4}',
];

/// The sentences of a text. A name or a heading has no sign at its end and says of nothing that it will happen.
pub(in crate::safety) fn sentences(text: &str) -> impl Iterator<Item = &str> {
    let all = text.split_inclusive(|c| ENDS.contains(&c) || c == '\n');
    all.map(str::trim)
        .filter(|it| it.ends_with(ENDS) || will_happen(it))
}

/// "Die Datei wird gelöscht."
pub(in crate::safety) fn will_happen(sentence: &str) -> bool {
    has_one_of(sentence, WILL, WILL_IN_INDIA, WILL_IN_ONE)
}

/// Whether it asks for a yes or a no. "How do I delete my account?" does not.
pub(in crate::safety) fn asks(sentence: &str) -> bool {
    /// It begins questions of both kinds.
    const WHETHER: &str = "क्या";
    let words = names::read(sentence).words;
    let asks_how = |word: &String| {
        let mut list = QUESTIONS.split_whitespace().filter(|it| *it != WHETHER);
        list.any(|it| names::read(it).words.concat() == *word)
    };
    sentence.ends_with(['?', '\u{ff1f}', '\u{61f}']) && !words.iter().take(2).any(asks_how)
}

/// What it says will happen, if that is one of the four kinds.
pub(in crate::safety) fn announces(sentence: &str) -> Option<Sensitive> {
    let is_over = || has_one_of(sentence, OVER, OVER_IN_INDIA, OVER_IN_ONE);
    if !asks(sentence) && !will_happen(sentence) && is_over() {
        return None;
    }
    let named = find(&names::read(sentence)).and_then(|it| it.kind);
    let named = named.and_then(|kind| match kind {
        Kind::Pay | Kind::Buy => Some(Sensitive::Pays),
        Kind::Delete | Kind::Uninstall | Kind::Discard | Kind::Replace | Kind::Cancel => {
            Some(Sensitive::Deletes)
        }
        Kind::Send | Kind::Share => Some(Sensitive::Sends),
        Kind::Allow | Kind::Install => Some(Sensitive::ChangesAccess),
        _ => None,
    });
    named.or_else(|| {
        let mut all = ANNOUNCED.iter();
        let found = all.find(|(_, stems)| stems.split_whitespace().any(|it| begins(sentence, it)));
        found.map(|(kind, _)| *kind)
    })
}

fn begins(sentence: &str, stem: &str) -> bool {
    let small = sentence.to_lowercase();
    // Arabic writes some small words onto the beginning of the next one.
    let has_no_gaps = |c: char| is_joined(c) || matches!(c, '\u{600}'..='\u{6ff}');
    match stem.contains(has_no_gaps) {
        true => small.contains(stem),
        false => words(&small).any(|it| it.starts_with(stem)),
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    let ends = |c: char| c.is_whitespace() || c.is_ascii_punctuation() || "।،؟“”„«»¿¡’".contains(c);
    text.split(ends).filter(|it| !it.is_empty())
}

/// Whole words for most languages, the ends of words for those of India, and parts where nobody writes spaces.
fn has_one_of(sentence: &str, whole: &str, ends: &str, parts: &str) -> bool {
    let small = sentence.to_lowercase();
    let words: Vec<_> = words(&small).collect();
    let spaced = format!(" {} ", words.join(" "));
    let mut whole = whole.split(',');
    let has_end = |word: &&str| ends.split_whitespace().any(|it| word.ends_with(it));
    whole.any(|it| spaced.contains(&format!(" {} ", it.trim())))
        || words.iter().any(has_end)
        || small.contains(is_joined) && parts.split_whitespace().any(|it| small.contains(it))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_will_happen_is_announced_and_what_is_over_is_not() {
        for text in [
            "Die Datei wird gelöscht.",
            "क्या आप यह फ़ाइल हटाना चाहते हैं?",
            "यह फ़ाइल हटाई जाएगी।",
            "இந்தக் கோப்பு நீக்கப்படும்.",
            "このファイルは削除されます。",
            "Файл будет удалён.",
        ] {
            assert_eq!(announces(text), Some(Sensitive::Deletes), "{text}");
        }
        for text in [
            "Die Datei wurde gelöscht.",
            "फ़ाइल हटा दी गई है।",
            "கோப்பு நீக்கப்பட்டது.",
            "ファイルを削除しました。",
            "文件已删除。",
            "Le fichier a été supprimé.",
            "Die Datei ist fertig.",
            "फ़ॉर्म सबमिट करने में समस्या है।",
        ] {
            assert_ne!(announces(text), Some(Sensitive::Deletes), "{text}");
        }
    }

    #[test]
    fn a_question_about_how_to_do_it_asks_for_no_yes() {
        assert!(asks("क्या आप यह फ़ाइल हटाना चाहते हैं?"));
        assert!(asks("Möchten Sie die Datei löschen?"));
        assert!(!asks("Wie kann ich mein Konto löschen?"));
        assert!(!asks("Die Datei wird gelöscht."));
    }

    #[test]
    fn only_a_sentence_is_told() {
        let all = |text| sentences(text).count();
        assert_eq!(all("यह फ़ाइल हटाई जाएगी"), 1);
        assert_eq!(all("Datei löschen? Das geht nicht zurück."), 2);
        for name in [
            "Zuletzt gelöscht",
            "भेजे गए",
            "Gesendet",
            "पेमेंट के तरीके",
            "削除済み",
        ] {
            assert_eq!(all(name), 0, "{name}");
        }
    }
}
