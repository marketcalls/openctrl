//! What systems and mail apps call the place for what was deleted. Whatever lands there is deleted, and whoever opens it only
//! looks.

use super::names;
use super::ordered::is_in;
use std::collections::HashSet;
use std::sync::OnceLock;

/// In each language first the bin of the system, and then the folder of a mail app.
pub(super) const BINS: &str = "\
    trash, trash bin, trash can, bin, recycle bin, recycling bin, rubbish bin, wastebasket, waste bin, deleted, deleted items, \
    deleted messages, deleted mail, deleted files, recently deleted, \
    papierkorb, gelöscht, gelöschte elemente, gelöschte objekte, gelöschte nachrichten, zuletzt gelöscht, \
    corbeille, éléments supprimés, messages supprimés, supprimés, récemment supprimés, suppressions récentes, \
    papelera, papelera de reciclaje, elementos eliminados, mensajes eliminados, eliminados, eliminado recientemente, \
    cestino, posta eliminata, elementi eliminati, messaggi eliminati, eliminati, eliminati di recente, \
    lixo, lixeira, reciclagem, itens excluídos, itens eliminados, excluídos, apagados, apagados recentemente, \
    prullenbak, prullenmand, verwijderde items, verwijderd, recent verwijderd, \
    kosz, elementy usunięte, usunięte, ostatnio usunięte, \
    çöp kutusu, geri dönüşüm kutusu, silinmiş öğeler, silinenler, son silinenler, \
    sampah, tempat sampah, keranjang sampah, item terhapus, baru dihapus, \
    papperskorgen, papperskorg, borttaget, nyligen raderade, papirkurv, slettet post, slettede elementer, roskakori, \
    корзина, удаленные, удалённые, недавно удаленные, недавно удалённые, \
    سلة المهملات, المهملات, العناصر المحذوفة, المحذوفات, ردی کی ٹوکری, حذف شدہ آئٹمز, \
    ゴミ箱, ごみ箱, 削除済み, 削除済みアイテム, 最近削除した項目, \
    废纸篓, 回收站, 垃圾桶, 垃圾桶, 資源回收筒, 已删除, 已删除邮件, 已刪除的郵件, 最近删除, \
    휴지통, 지운 편지함, 삭제된 항목, 최근 삭제된 항목, \
    ट्रैश, ट्रॅश, बिन, रीसायकल बिन, रीसाइकल बिन, रीसाइक्लिंग बिन, रिसायकल बिन, कचरा, कचरा पेटी, कचरापेटी, कूड़ेदान, हटाए गए, \
    हटाए गए आइटम, हटाए गए संदेश, हाल ही में हटाए गए, हटवलेले आयटम, \
    ட்ராஷ், குப்பை, குப்பைத் தொட்டி, குப்பைத்தொட்டி, மறுசுழற்சித் தொட்டி, நீக்கப்பட்டவை, நீக்கியவை, \
    ట్రాష్, చెత్త, చెత్తబుట్ట, రీసైకిల్ బిన్, తొలగించినవి, తొలగించిన అంశాలు, \
    ট্র্যাশ, রিসাইকেল বিন, মুছে ফেলা আইটেম, ટ્રેશ, રીસાઇકલ બિન, કચરાપેટી, કાઢી નાખેલી આઇટમ્સ, \
    ಟ್ರ್ಯಾಶ್, ಅನುಪಯುಕ್ತ, ಮರುಬಳಕೆ ಬಿನ್, ಅಳಿಸಲಾದ ಐಟಂಗಳು, ട്രാഷ്, ചവറ്റുകുട്ട, റീസൈക്കിൾ ബിൻ, ഇല്ലാതാക്കിയ ഇനങ്ങൾ, \
    ਟ੍ਰੈਸ਼, ਰੱਦੀ, ਰੀਸਾਈਕਲ ਬਿਨ";

/// The name says nothing else. How many things lie there may stand behind it.
pub(super) fn is_bin(name: &str) -> bool {
    is_called_so(&names::read(name).words)
}

/// For a question, which is in English.
pub(super) fn in_english(name: &str) -> String {
    const KNOWN: &str = "trash bin deleted wastebasket";
    let words = names::read(name).words;
    match words.iter().any(|word| is_in(KNOWN, word)) {
        true => names::shown(name, 20),
        false => "the bin".into(),
    }
}

/// "Move to Deleted Items" and "Move 3 messages to the bin".
pub(super) fn moves_there(words: &[String]) -> bool {
    let moves = words.first().is_some_and(|it| it == "move");
    let to = words.iter().rposition(|it| it == "to");
    let place = to.map(|at| &words[at + 1..]).unwrap_or_default();
    let place = place.strip_prefix(&["the".into()]).unwrap_or(place);
    moves && is_called_so(place)
}

fn is_called_so(words: &[String]) -> bool {
    static KNOWN: OnceLock<HashSet<String>> = OnceLock::new();
    let names = || BINS.split(',').map(|it| plain(&names::read(it).words));
    KNOWN
        .get_or_init(|| names().collect())
        .contains(&plain(words))
}

fn plain(words: &[String]) -> String {
    let is_number = |word: &&String| word.bytes().all(|it| it.is_ascii_digit());
    words
        .iter()
        .filter(|word| !is_number(word))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bin_is_known_by_every_name_and_nothing_else_is() {
        for name in [
            "Recycle Bin",
            "Trash (3)",
            "Papierkorb",
            "ट्रैश",
            "Deleted Items 12",
            "ゴミ箱",
        ] {
            assert!(is_bin(name), "{name}");
        }
        for name in [
            "",
            "3",
            "Cabin",
            "Trash talk",
            "Binary",
            "Deleted scenes",
            "कचरा गाड़ी",
            "Inbox",
        ] {
            assert!(!is_bin(name), "{name}");
        }
    }
}
