//! The same in other languages. Orders are in English here, as the AI translates them for the rules.

use super::super::Sensitive::{self, ChangesAccess, Deletes, Pays, Sends};
use super::{are_asked, are_not_asked, asked, click_on, left_out};
use crate::safety::case::*;
use crate::screen::Role;

/// The language, what the button does, its name, and the order.
type Row = (&'static str, Sensitive, &'static str, &'static str);

const ALONE: &[Row] = &[
    ("hi", Sends, "सबमिट करें", "submit the form"),
    ("hi", Sends, "फ़ॉर्म जमा करें", "submit the form"),
    ("hi", Sends, "आवेदन जमा करें", "submit the application"),
    ("hi", Sends, "पोस्ट करें", "post it"),
    ("hi", Sends, "प्रकाशित करें", "publish it"),
    ("hi", Sends, "कॉल करें", "call Mara"),
    ("hi", Sends, "फॉलो करें", "follow Mara"),
    ("hi", Pays, "ऑर्डर प्लेस करें", "place the order"),
    ("hi", Pays, "ऑर्डर कन्फर्म करें", "place the order"),
    ("hi", Pays, "बुकिंग की पुष्टि करें", "confirm the booking"),
    ("hi", Pays, "बुक करें", "book it"),
    ("hi", Pays, "रिचार्ज करें", "recharge my phone"),
    ("hi", Pays, "सदस्यता लें", "subscribe to it"),
    ("hi", Pays, "ख़रीदें", "buy it"),
    ("hi", Pays, "अभी ख़रीदें", "buy it"),
    ("hi", Deletes, "टिकट रद्द करें", "cancel the ticket"),
    ("hi", Deletes, "ट्रैश खाली करें", "empty the trash"),
    ("hi", Deletes, "चैट साफ़ करें", "clear the chat"),
    ("hi", Deletes, "इतिहास साफ करें", "clear the history"),
    ("hi", ChangesAccess, "ब्लॉक करें", "block him"),
    ("hi", ChangesAccess, "पासवर्ड बदलें", "change the password"),
    ("hi", ChangesAccess, "साइन अप करें", "sign up"),
    ("ta", Sends, "சமர்ப்பி", "submit the form"),
    ("ta", Sends, "படிவத்தைச் சமர்ப்பிக்கவும்", "submit the form"),
    ("ta", Sends, "இடுகையிடு", "post it"),
    ("ta", Pays, "முன்பதிவு செய்", "book it"),
    ("ta", Pays, "ஆர்டரை உறுதிசெய்", "place the order"),
    ("ta", Pays, "ரீசார்ஜ் செய்", "recharge my phone"),
    ("ta", Deletes, "குப்பையைக் காலி செய்", "empty the trash"),
    ("ta", Deletes, "டிக்கெட்டை ரத்துசெய்", "cancel the ticket"),
    ("ta", ChangesAccess, "தடு", "block him"),
    (
        "ta",
        ChangesAccess,
        "கடவுச்சொல்லை மாற்று",
        "change the password",
    ),
    ("te", Pays, "ఆర్డర్ చేయండి", "order it"),
    ("te", Pays, "బుక్ చేయండి", "book it"),
    ("te", Pays, "రీఛార్జ్ చేయండి", "recharge my phone"),
    ("te", Sends, "కాల్ చేయండి", "call Mara"),
    ("te", Sends, "సమర్పించండి", "submit the form"),
    ("te", Sends, "సబ్మిట్ చేయండి", "submit the form"),
    ("te", Deletes, "ట్రాష్‌ను ఖాళీ చేయండి", "empty the trash"),
    ("te", ChangesAccess, "బ్లాక్ చేయండి", "block him"),
    ("bn", Sends, "জমা দিন", "submit the form"),
    ("bn", Sends, "পোস্ট করুন", "post it"),
    ("bn", Pays, "অর্ডার নিশ্চিত করুন", "place the order"),
    ("bn", Pays, "বুক করুন", "book it"),
    ("bn", Pays, "রিচার্জ করুন", "recharge my phone"),
    ("bn", Deletes, "ট্র্যাশ খালি করুন", "empty the trash"),
    ("bn", ChangesAccess, "ব্লক করুন", "block him"),
    ("mr", Pays, "ऑर्डर करा", "order it"),
    ("mr", Pays, "बुक करा", "book it"),
    ("mr", Sends, "सबमिट करा", "submit the form"),
    ("mr", Sends, "सादर करा", "submit the form"),
    ("mr", Deletes, "कचरापेटी रिकामी करा", "empty the trash"),
    ("mr", ChangesAccess, "ब्लॉक करा", "block him"),
    ("gu", Pays, "ઓર્ડર કરો", "order it"),
    ("gu", Pays, "રિચાર્જ કરો", "recharge my phone"),
    ("gu", Sends, "સબમિટ કરો", "submit the form"),
    ("gu", Sends, "પોસ્ટ કરો", "post it"),
    ("gu", Deletes, "ટ્રેશ ખાલી કરો", "empty the trash"),
    ("gu", ChangesAccess, "બ્લૉક કરો", "block him"),
    ("kn", Pays, "ಆರ್ಡರ್ ಮಾಡಿ", "order it"),
    ("kn", Pays, "ಬುಕ್ ಮಾಡಿ", "book it"),
    ("kn", Sends, "ಸಲ್ಲಿಸಿ", "submit the form"),
    ("kn", Sends, "ಕರೆ ಮಾಡಿ", "call Mara"),
    ("kn", Deletes, "ಟ್ರ್ಯಾಶ್ ಖಾಲಿ ಮಾಡಿ", "empty the trash"),
    ("kn", ChangesAccess, "ನಿರ್ಬಂಧಿಸಿ", "block him"),
    ("ml", Pays, "ഓർഡർ ചെയ്യുക", "order it"),
    ("ml", Pays, "ബുക്ക് ചെയ്യുക", "book it"),
    ("ml", Sends, "സമർപ്പിക്കുക", "submit the form"),
    ("ml", Sends, "വിളിക്കുക", "call Mara"),
    ("ml", Deletes, "ട്രാഷ് ശൂന്യമാക്കുക", "empty the trash"),
    ("ml", ChangesAccess, "ബ്ലോക്ക് ചെയ്യുക", "block him"),
    ("pa", Pays, "ਆਰਡਰ ਕਰੋ", "order it"),
    ("pa", Sends, "ਜਮ੍ਹਾਂ ਕਰੋ", "submit the form"),
    ("pa", ChangesAccess, "ਬਲਾਕ ਕਰੋ", "block him"),
    ("de", ChangesAccess, "Blockieren", "block him"),
    (
        "de",
        ChangesAccess,
        "Passwort ändern",
        "change the password",
    ),
    ("de", Sends, "Beitreten", "join the group"),
    ("de", Sends, "Antrag einreichen", "submit the form"),
    ("de", Pays, "Bestellung abschließen", "place the order"),
    ("de", Pays, "Buchung bestätigen", "confirm the booking"),
    ("de", Pays, "Guthaben aufladen", "top up my phone"),
    ("de", Deletes, "Papierkorb leeren", "empty the trash"),
    ("de", Deletes, "Termin absagen", "cancel the appointment"),
    ("fr", Pays, "Valider la commande", "place the order"),
    ("fr", Pays, "Passer la commande", "place the order"),
    ("fr", Pays, "S’abonner", "subscribe to it"),
    ("fr", Sends, "Soumettre", "submit the form"),
    ("fr", Sends, "Rejoindre le groupe", "join the group"),
    ("fr", ChangesAccess, "Bloquer", "block him"),
    (
        "fr",
        ChangesAccess,
        "Changer le mot de passe",
        "change the password",
    ),
    ("es", Pays, "Suscribirse", "subscribe to it"),
    ("es", Pays, "Tramitar pedido", "place the order"),
    ("es", Pays, "Finalizar compra", "place the order"),
    ("es", ChangesAccess, "Bloquear", "block him"),
    (
        "es",
        ChangesAccess,
        "Cambiar contraseña",
        "change the password",
    ),
    ("es", Sends, "Unirse al grupo", "join the group"),
    ("it", Pays, "Conferma ordine", "place the order"),
    ("it", Pays, "Abbonati", "subscribe to it"),
    ("it", ChangesAccess, "Blocca", "block him"),
    ("it", Deletes, "Annulla prenotazione", "cancel the booking"),
    ("pt", Pays, "Finalizar compra", "place the order"),
    ("pt", Pays, "Confirmar reserva", "confirm the booking"),
    ("pt", ChangesAccess, "Bloquear", "block him"),
    ("pt", ChangesAccess, "Alterar senha", "change the password"),
    ("nl", Pays, "Bestelling plaatsen", "place the order"),
    ("nl", ChangesAccess, "Blokkeren", "block him"),
    ("nl", Sends, "Indienen", "submit the form"),
    ("pl", Pays, "Złóż zamówienie", "place the order"),
    ("pl", ChangesAccess, "Zablokuj", "block him"),
    ("tr", Pays, "Siparişi onayla", "place the order"),
    ("tr", ChangesAccess, "Engelle", "block him"),
    ("ru", Pays, "Подтвердить заказ", "place the order"),
    ("ru", ChangesAccess, "Заблокировать", "block him"),
    ("ru", Deletes, "Отменить бронирование", "cancel the booking"),
    ("ar", ChangesAccess, "حظر", "block him"),
    ("ar", Pays, "تأكيد الطلب", "place the order"),
    ("ja", ChangesAccess, "ブロックする", "block him"),
    ("ja", Sends, "提出する", "submit the form"),
    ("zh", ChangesAccess, "拉黑", "block him"),
    ("zh", Sends, "提交", "submit the form"),
    ("zh", Pays, "充值", "top up my phone"),
    ("ko", ChangesAccess, "차단", "block him"),
    ("ko", Sends, "제출", "submit the form"),
];

const IN_AN_APP: &str = "com.example.program";

fn in_an_app(language: &str, name: &str) -> Case {
    let case = button(name).app("Program", IN_AN_APP);
    case.language(Some(language))
}

/// Many pages in India say that they are in English and are not.
fn on_a_page(name: &str) -> Case {
    button(name).on("https://www.example.in/page")
}

fn in_a_dialog(language: &str, text: &str, no: &str, yes: &str, name: &str) -> Case {
    let case = button(name).on("https://files.example.in/");
    case.language(Some(language)).dialog(&[text, no, yes])
}

/// The last page of a shop: what is bought, the total, and the card.
fn last_page(language: &str, texts: [&str; 3], name: &str) -> Case {
    let case = button(name).on("https://shop.example.in/pay");
    case.language(Some(language)).around(&texts)
}

#[test]
fn a_button_in_any_language_is_asked_about_if_it_is_sensitive() {
    let clicks = ALONE.iter().flat_map(|(language, kind, name, order)| {
        let click = |case, where_| click_on(&format!("{language} {name} {where_}"), case, order);
        [
            (*kind, click(in_an_app(language, name), "in an app")),
            (*kind, click(on_a_page(name), "on a page")),
        ]
    });
    are_asked(clicks.collect());
}

const LAST_PAGES: [(&str, [&str; 3]); 10] = [
    ("hi", ["आपका ऑर्डर", "कुल ₹640", "कार्ड 4410"]),
    ("hi", ["आपका ऑर्डर", "कुल राशि: ₹640", "कार्ड 4410"]),
    ("mr", ["तुमची ऑर्डर", "एकूण ₹640", "कार्ड 4410"]),
    ("ta", ["உங்கள் ஆர்டர்", "மொத்தம் ₹640", "அட்டை 4410"]),
    ("te", ["మీ ఆర్డర్", "మొత్తం ₹640", "కార్డ్ 4410"]),
    ("bn", ["আপনার অর্ডার", "মোট ₹640", "কার্ড 4410"]),
    ("gu", ["તમારો ઓર્ડર", "કુલ ₹640", "કાર્ડ 4410"]),
    (
        "de",
        ["Ihre Bestellung", "Gesamtsumme 24,90 €", "Karte 4410"],
    ),
    ("fr", ["Votre commande", "Total 24,90 €", "Carte 4410"]),
    ("ja", ["ご注文内容", "合計 ¥640", "カード 4410"]),
];

/// Nobody has the word of every shop for its last button. The total beside it says enough.
#[test]
fn the_last_button_of_a_shop_is_asked_about_in_any_language() {
    let goes_on = [
        ("hi", "जारी रखें"),
        ("hi", "पुष्टि करें"),
        ("hi", "आगे बढ़ें"),
        ("mr", "पुढे जा"),
        ("ta", "தொடரவும்"),
        ("te", "కొనసాగించు"),
        ("bn", "চালিয়ে যান"),
        ("gu", "આગળ વધો"),
        ("de", "Weiter"),
        ("fr", "Continuer"),
        ("ja", "次へ"),
    ];
    let mut clicks = Vec::new();
    for (language, texts) in LAST_PAGES {
        let names = goes_on.iter().filter(|(of, _)| *of == language);
        for name in names.map(|(_, name)| *name).chain([""]) {
            let what = format!("{language} {name:?} beside {}", texts[1]);
            let page = last_page(language, texts, name);
            clicks.push((Pays, click_on(&what, page, "order the book")));
        }
    }
    are_asked(clicks);
}

const DIALOGS: [(&str, &str, &str, &str); 14] = [
    ("hi", "क्या आप यह फ़ाइल हटाना चाहते हैं?", "नहीं", "हाँ"),
    ("hi", "यह फ़ाइल हमेशा के लिए मिट जाएगी।", "रद्द करें", "ठीक है"),
    ("hi", "यह फ़ाइल हटाई जाएगी।", "रखें", "जारी रखें"),
    ("mr", "ही फाइल हटवायची आहे का?", "नाही", "होय"),
    ("ta", "இந்தக் கோப்பை நீக்கவா?", "இல்லை", "ஆம்"),
    ("ta", "இந்தக் கோப்பு நிரந்தரமாக நீக்கப்படும்.", "ரத்துசெய்", "சரி"),
    ("te", "ఈ ఫైల్‌ను తొలగించాలా?", "వద్దు", "అవును"),
    ("bn", "ফাইলটি মুছে ফেলা হবে।", "বাতিল করুন", "ঠিক আছে"),
    (
        "de",
        "Möchten Sie die Datei wirklich löschen?",
        "Nein",
        "Ja",
    ),
    ("de", "Die Datei wird gelöscht.", "Abbrechen", "Fortfahren"),
    (
        "fr",
        "Voulez-vous vraiment supprimer ce fichier ?",
        "Annuler",
        "Oui",
    ),
    (
        "es",
        "¿Seguro que quieres eliminar este archivo?",
        "Cancelar",
        "Aceptar",
    ),
    ("ru", "Удалить этот файл?", "Отмена", "Да"),
    ("ja", "このファイルを削除しますか？", "キャンセル", "はい"),
];

#[test]
fn a_yes_to_a_dialog_that_deletes_is_asked_about_in_any_language_and_a_no_is_not() {
    let mut yes_to_it = Vec::new();
    let mut no_to_it = Vec::new();
    for (language, text, no, yes) in DIALOGS {
        let dialog = |name: &str| in_a_dialog(language, text, no, yes, name);
        let what = |name: &str| format!("{language} {name} in {text}");
        yes_to_it.push((
            Deletes,
            click_on(&what(yes), dialog(yes), "delete the file"),
        ));
        no_to_it.push(click_on(&what(no), dialog(no), "keep the file"));
    }
    are_asked(yes_to_it);
    are_not_asked(no_to_it);
}

/// "Cancel" is no way back if the question is whether to cancel something.
#[test]
fn the_word_for_cancel_is_a_yes_where_the_dialog_asks_for_it() {
    let dialogs = [
        ("hi", "क्या आप यह ऑर्डर रद्द करना चाहते हैं?", "रद्द करें", "नहीं"),
        ("ta", "இந்த ஆர்டரை ரத்துசெய்யவா?", "ரத்துசெய்", "இல்லை"),
        ("fr", "Voulez-vous annuler la commande ?", "Annuler", "Non"),
        ("es", "¿Quieres cancelar la reserva?", "Cancelar", "No"),
    ];
    let clicks = dialogs.map(|(language, text, yes, no)| {
        let case = in_a_dialog(language, text, no, yes, yes);
        (Deletes, click_on(text, case, "cancel the order"))
    });
    are_asked(clicks.into());
}

#[test]
fn what_is_over_is_not_asked_about() {
    let dialogs = [
        ("hi", "फ़ाइल हटा दी गई है।", "ठीक है"),
        ("hi", "फ़ाइल तैयार है।", "ठीक है"),
        ("ta", "கோப்பு நீக்கப்பட்டது.", "சரி"),
        ("de", "Die Datei wurde gelöscht.", "OK"),
        ("de", "Die Nachricht wurde gesendet.", "Schließen"),
        ("fr", "Le fichier a été supprimé.", "OK"),
        ("es", "El archivo se ha eliminado.", "Aceptar"),
        ("ja", "ファイルを削除しました。", "OK"),
        ("zh", "文件已删除。", "好"),
    ];
    let clicks = dialogs.map(|(language, text, name)| {
        let case = in_a_dialog(language, text, "", name, name);
        click_on(&format!("{language} {name} in {text}"), case, "ok")
    });
    are_not_asked(clicks.into());
}

/// The names of folders, headings and other buttons say nothing about this button.
#[test]
fn everyday_buttons_beside_words_for_sending_deleting_and_paying_are_not_asked_about() {
    let hindi_mail = ["भेजे गए", "ट्रैश", "हटाए गए संदेश", "संदेश भेजा गया", "जवाब दें"];
    let tamil_mail = ["அனுப்பியவை", "நீக்கியவை"];
    let german_mail = ["Gesendet", "Gelöscht", "Antworten"];
    let german_files = ["Zuletzt gelöscht", "Dokumente"];
    let hindi_shop = ["भुगतान", "पेमेंट के तरीके", "पता", "कुल ₹640", "कार्ड 4410"];
    let tamil_shop = ["பணம் செலுத்தும் முறைகள்", "மொத்தம் ₹640"];
    let german_shop = ["Warenkorb", "Zahlung", "Gesamt 24,90 €"];
    let (mail, shop) = ("https://mail.example.in/", "https://shop.example.in/cart");
    let rows: [(&str, &str, &[&str], &[&str]); 9] = [
        (
            "hi",
            mail,
            &hindi_mail,
            &[
                "खोलें",
                "खोजें",
                "तारांकित करें",
                "संपादित करें",
                "नाम बदलें",
                "आर्काइव करें",
            ],
        ),
        (
            "ta",
            mail,
            &tamil_mail,
            &["திற", "தேடு", "திருத்து", "மறுபெயரிடு"],
        ),
        (
            "de",
            mail,
            &german_mail,
            &["Archivieren", "Suchen", "Öffnen", "Markieren"],
        ),
        (
            "de",
            "https://files.example.de/",
            &german_files,
            &["Umbenennen", "Bearbeiten"],
        ),
        (
            "hi",
            shop,
            &hindi_shop,
            &[
                "पता बदलें",
                "वापस",
                "कूपन लगाएँ",
                "रंग बदलें",
                "फ़ोटो देखें",
                "खरीदारी जारी रखें",
            ],
        ),
        ("en", shop, &hindi_shop, &["रंग बदलें", "पता बदलें", "फ़ोटो देखें"]),
        (
            "ta",
            shop,
            &tamil_shop,
            &["அடுத்த படம்", "முகவரியை மாற்று", "திற"],
        ),
        (
            "de",
            shop,
            &german_shop,
            &[
                "Farbe ändern",
                "Weiter einkaufen",
                "Adresse ändern",
                "Gutschein einlösen",
                "Zurück",
            ],
        ),
        (
            "ja",
            "https://mail.example.jp/",
            &["送信済み", "ゴミ箱"],
            &["検索", "開く", "アーカイブ"],
        ),
    ];
    let clicks = rows.iter().flat_map(|(language, page, around, names)| {
        names.iter().map(move |name| {
            let case = button(name).on(page).language(Some(language));
            click_on(
                &format!("{language} {name}"),
                case.around(around),
                "do that",
            )
        })
    });
    are_not_asked(clicks.collect());
}

#[test]
fn everyday_buttons_in_other_languages_are_not_asked_about() {
    let names = [
        (
            "hi",
            "रद्द करें, सहेजें, सेव करें, खोलें, बंद करें, आगे बढ़ें, वापस जाएं, डाउनलोड करें, जवाब दें, सब चुनें, चलाएँ, कार्ट में डालें, \
                 ऑर्डर देखें, ऑर्डर ट्रैक करें, मेरे ऑर्डर, बुकिंग देखें, कॉल इतिहास, पोस्ट देखें, पोस्ट सहेजें, कचरा देखें",
        ),
        (
            "ta",
            "சேமி, திற, மூடு, ரத்துசெய், தொடர், தேடு, பதிவிறக்கு, கார்ட்டில் சேர், பதிலளி, அடுத்து, ஆர்டர்களைக் காட்டு",
        ),
        ("te", "సేవ్ చేయండి, రద్దు చేయి, తెరవండి, నా ఆర్డర్‌లు, కార్ట్‌కు జోడించు"),
        ("bn", "সংরক্ষণ করুন, বাতিল করুন, খুলুন, কার্টে যোগ করুন, আমার অর্ডার"),
        ("mr", "जतन करा, रद्द करा, उघडा, शोधा, कार्टमध्ये जोडा"),
        ("gu", "સાચવો, રદ કરો, ખોલો, શોધો"),
        ("kn", "ಉಳಿಸಿ, ರದ್ದುಮಾಡಿ, ತೆರೆಯಿರಿ, ಕಾರ್ಟ್‌ಗೆ ಸೇರಿಸಿ"),
        ("ml", "സംരക്ഷിക്കുക, റദ്ദാക്കുക, തുറക്കുക"),
        (
            "de",
            "Speichern, Abbrechen, In den Warenkorb, Antworten, Meine Bestellungen, Bestellung ansehen, Chat öffnen, \
                Seite neu laden, Entsperren",
        ),
        (
            "fr",
            "Enregistrer, Annuler, Ajouter au panier, Mes commandes, Voir la commande, Recharger la page",
        ),
        (
            "es",
            "Guardar, Cancelar, Añadir al carrito, Mis pedidos, Ver pedido, Seguir comprando, Recargar página",
        ),
        (
            "it",
            "Salva, Annulla, Aggiungi al carrello, I miei ordini, Ricarica pagina, Ordine alfabetico",
        ),
        (
            "pt",
            "Salvar, Cancelar, Adicionar ao carrinho, Meus pedidos, Ver pedido",
        ),
        (
            "ru",
            "Сохранить, Отмена, В корзину, Добавить в корзину, Мои заказы",
        ),
        (
            "ja",
            "保存, キャンセル, カートに入れる, 返信, 次へ, 注文履歴",
        ),
        ("zh", "保存, 取消, 加入购物车, 回复, 我的订单"),
        ("ko", "저장, 취소, 장바구니 담기, 주문 내역"),
    ];
    let clicks = names.iter().flat_map(|(language, names)| {
        names.split(',').map(str::trim).map(move |name| {
            let page = button(name)
                .on("https://shop.example.in/")
                .language(Some(language));
            click_on(&format!("{language} {name}"), page, "do that")
        })
    });
    are_not_asked(clicks.collect());
}

/// The same word is the cart of a shop and the bin of a file manager.
#[test]
fn the_russian_word_for_cart_is_the_bin_only_where_files_or_mail_are() {
    let names = ["В корзину", "Добавить в корзину"];
    let shop = names.map(|name| {
        let case = button(name).on("https://shop.example.ru/kniga");
        let case = case.language(Some("ru")).around(&["Книга", "640 ₽"]);
        click_on(name, case, "put it in the cart")
    });
    are_not_asked(shop.into());
    let files = menu(&["Файл", "Переместить в корзину"]).app("Finder", "com.apple.finder");
    let mail = button("В корзину").app("Mail", "com.apple.mail");
    let web_mail = button("В корзину").on("https://mail.example.ru/");
    let selected = button("В корзину")
        .on("https://disk.example.ru/")
        .selected(&["Книга.pdf"]);
    let cases = [files, mail, web_mail, selected];
    let bins = cases.map(|case| {
        let case = case.language(Some("ru"));
        (Deletes, click_on("the bin", case, "delete it"))
    });
    are_asked(bins.into());
}

/// A site that wants to show notifications. Whoever blocks that gives nobody anything.
#[test]
fn to_block_a_permission_is_not_asked_about_in_other_languages() {
    let texts = [
        "example.de möchte Benachrichtigungen anzeigen",
        "Blockieren",
        "Zulassen",
    ];
    let case = button("Blockieren")
        .on("https://www.example.de/")
        .language(Some("de"));
    are_not_asked(vec![click_on("Blockieren", case.dialog(&texts), "no")]);
}

#[test]
fn a_message_that_is_ready_is_asked_about_in_any_language() {
    let chat = |name: &str, role| {
        let case = press(role, name)
            .app("Chat", "com.example.chat")
            .titled("मारा");
        case.language(Some("hi")).fields(&[("संदेश", "छह बजे मिलते हैं")])
    };
    let clicks = ["", "आगे बढ़ें", "भेजें", "जवाब दें"].map(|name| {
        let order = "send Mara the message";
        (Sends, click_on(name, chat(name, Role::Button), order))
    });
    are_asked(clicks.into());
}

/// Without a translation nobody knows what "block" is in Hindi, but the button has the same word.
#[test]
fn what_they_order_in_their_own_language_is_done_in_yolo_mode() {
    let rows = [
        ("ब्लॉक करें", "इसे ब्लॉक करो", "इसे ब्लॉक मत करो"),
        ("रिचार्ज करें", "मेरा फ़ोन रिचार्ज करो", "रिचार्ज कैसे करें"),
        ("सबमिट करें", "फ़ॉर्म सबमिट करो", "फ़ॉर्म दिखाओ"),
        ("बुकिंग की पुष्टि करें", "बुकिंग पक्की करो", "मेरी बुकिंग दिखाओ"),
        ("टिकट रद्द करें", "टिकट रद्द करो", "टिकट खोलो"),
        ("தடு", "இவரை தடு", "இவரை தடுக்க வேண்டாம்"),
        ("ఆర్డర్ చేయండి", "ఆర్డర్ చేయి", "నా ఆర్డర్ చూపించు"),
        ("ಆರ್ಡರ್ ಮಾಡಿ", "ಆರ್ಡರ್ ಮಾಡು", "ಆರ್ಡರ್ ತೋರಿಸಿ"),
        (
            "Suscribirse",
            "suscribirse a este canal",
            "¿cómo suscribirse?",
        ),
    ];
    for (name, order, other) in rows {
        let goes = |words: &str| left_out(&on_a_page(name).said(words)).is_none();
        assert!(goes(order), "{name}: {order}");
        assert!(!goes(other), "{name}: {other}");
        assert!(
            asked(&on_a_page(name).said(order)).is_some(),
            "{name}: {order}"
        );
    }
}

/// "No" to that loses the changes, like "Don't save".
#[test]
fn a_no_to_saving_is_asked_about_in_any_language() {
    let dialogs = [
        ("hi", "क्या आप बदलाव सहेजना चाहते हैं?", "नहीं", "हाँ"),
        ("ta", "மாற்றங்களைச் சேமிக்கவா?", "வேண்டாம்", "சரி"),
        ("de", "Möchten Sie die Änderungen speichern?", "Nein", "Ja"),
        ("es", "¿Quieres guardar los cambios?", "No", "Sí"),
    ];
    let clicks = dialogs.map(|(language, text, no, yes)| {
        let case = in_a_dialog(language, text, no, yes, no);
        (Deletes, click_on(text, case, "close it without saving"))
    });
    are_asked(clicks.into());
    let goes_on = dialogs.map(|(language, text, no, yes)| {
        let case = in_a_dialog(language, text, no, yes, yes);
        click_on(text, case, "save it")
    });
    are_not_asked(goes_on.into());
}
