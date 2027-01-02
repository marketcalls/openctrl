//! Names that hold a thing and what is done to it, with anything between: "बुकिंग की अभी पुष्टि करें" and "Papierkorb jetzt leeren".
//! One list for the things and one for the verbs know more buttons than any list of whole names.

use super::super::bins::BINS;
use super::super::meaning::Kind;
use super::super::names;
use super::{everyday, plain, written};
use std::sync::OnceLock;

struct Pairs {
    kind: Kind,
    /// What such a button is called in English.
    english: Option<&'static str>,
    things: &'static str,
    verbs: &'static str,
}

const ORDERS: &str = "\
    bestellung, buchung, reservierung, kauf, commande, achat, réservation, compra, pedido, reserva, encomenda, ordine, acquisto, \
    prenotazione, bestelling, boeking, reservering, aankoop, zamówienie, zakup, rezerwację, siparişi, siparişini, rezervasyonu, \
    pesanan, pemesanan, pembelian, beställning, bokning, köp, заказ, покупку, бронирование, бронь, الطلب, الحجز, الشراء, \
    ऑर्डर, बुकिंग, टिकट, तिकीट, आरक्षण, खरीदारी, ஆர்டர், முன்பதிவு, முன்பதிவை, டிக்கெட், ఆర్డర్, బుకింగ్, టికెట్, టిక్కెట్, \
    অর্ডার, বুকিং, টিকিট, ઓર્ડર, બુકિંગ, ટિકિટ, ಆರ್ಡರ್, ಬುಕಿಂಗ್, ಟಿಕೆಟ್, ഓർഡർ, ബുക്കിംഗ്, ടിക്കറ്റ്, ਆਰਡਰ, ਬੁਕਿੰਗ, ਟਿਕਟ, آرڈر, بکنگ";

const ALL: &[Pairs] = &[
    Pairs {
        kind: Kind::Cancel,
        english: None,
        things: ORDERS,
        verbs: CANCEL,
    },
    Pairs {
        kind: Kind::Cancel,
        english: None,
        things: "abo, abonnement, mitgliedschaft, termin, flug, reise, rendez vous, adhésion, vol, suscripción, cita, vuelo, membresía, \
                 abbonamento, appuntamento, volo, assinatura, consulta, voo, lidmaatschap, afspraak, vlucht, subskrypcję, wizytę, \
                 aboneliği, randevuyu, langganan, prenumeration, подписку, запись, рейс, الاشتراك, الموعد, \
                 सदस्यता, सब्सक्रिप्शन, अपॉइंटमेंट, உறுப்பினர், சந்தா, சந்தாவை, సభ్యత్వం, సభ్యత్వాన్ని, সাবস্ক্রিপশন, સબ્સ્ક્રિપ્શન, ಚಂದಾದಾರಿಕೆ, \
                 സബ്സ്ക്രിപ്ഷൻ",
        verbs: CANCEL,
    },
    Pairs {
        kind: Kind::Buy,
        english: None,
        things: ORDERS,
        verbs: "bestätigen, abschließen, aufgeben, abschicken, absenden, valider, confirmer, passer, finaliser, confirmar, finalizar, \
                tramitar, completar, realizar, terminar, concluir, fechar, conferma, completa, concludi, finalizza, effettua, \
                bevestigen, plaatsen, afronden, potwierdź, złóż, onayla, tamamla, konfirmasi, selesaikan, bekräfta, slutför, \
                оформить, подтвердить, завершить, تأكيد, إتمام, \
                पुष्टि, कन्फर्म, कंफर्म, प्लेस, पूरा, पूरी, पक्का, पक्की, निश्चित, உறுதி, உறுதிசெய், உறுதிப்படுத்து, నిర్ధారించు, నిర్ధారించండి, ఖరారు, \
                নিশ্চিত, કન્ફર્મ, પુષ્ટિ, ದೃಢೀಕರಿಸಿ, ದೃಢಪಡಿಸಿ, സ്ഥിരീകരിക്കുക, ਪੁਸ਼ਟੀ, تصدیق",
    },
    Pairs {
        kind: Kind::Delete,
        english: Some("empty trash"),
        things: BINS,
        verbs: "leeren, entleeren, vider, vaciar, svuota, esvaziar, leegmaken, legen, opróżnij, boşalt, kosongkan, töm, tøm, tyhjennä, \
                очистить, إفراغ, खाली, रिकामी, रिकामा, காலி, ఖాళీ, খালি, ખાલી, ಖಾಲಿ, കാലി, കാലിയാക്കുക, ശൂന്യമാക്കുക, ਖਾਲੀ, خالی",
    },
    Pairs {
        kind: Kind::Delete,
        english: None,
        things: "chat, verlauf, chatverlauf, unterhaltung, historique, discussion, conversation, historial, conversación, cronologia, \
                 conversazione, histórico, conversa, geschiedenis, gesprek, historię, czat, geçmişi, sohbeti, riwayat, obrolan, \
                 historik, chatt, историю, чат, переписку, السجل, المحادثة, \
                 चैट, चॅट, इतिहास, हिस्ट्री, बातचीत, சாட், அரட்டை, உரையாடல், வரலாறு, வரலாற்றை, చాట్, చరిత్ర, చరిత్రను, চ্যাট, ইতিহাস, ચેટ, \
                 ઇતિહાસ, ಚಾಟ್, ಇತಿಹಾಸ, ചാറ്റ്, ചരിത്രം, ਚੈਟ, ਇਤਿਹਾਸ, چیٹ",
        verbs: "leeren, bereinigen, vider, vaciar, limpiar, svuota, pulisci, limpar, wissen, wyczyść, temizle, bersihkan, rensa, \
                очистить, مسح, साफ, क्लियर, क्लिअर, அழி, காலி, క్లియర్, తుడిచివేయి, পরিষ্কার, সাফ, સાફ, ક્લિયર, ಕ್ಲಿಯರ್, ತೆರವುಗೊಳಿಸಿ, \
                ക്ലിയർ, മായ്ക്കുക, ਸਾਫ, صاف",
    },
    Pairs {
        kind: Kind::Allow,
        english: Some("change password"),
        things: "passwort, kennwort, mot de passe, contraseña, password, senha, palavra passe, wachtwoord, hasło, şifreyi, şifre, parolayı, \
                 kata sandi, lösenord, пароль, كلمة المرور, كلمة السر, पासवर्ड, கடவுச்சொல், கடவுச்சொல்லை, పాస్‌వర్డ్, পাসওয়ার্ড, પાસવર્ડ, \
                 ಪಾಸ್‌ವರ್ಡ್, പാസ്‌വേഡ്, ਪਾਸਵਰਡ, پاس ورڈ",
        verbs: "ändern, zurücksetzen, speichern, changer, modifier, réinitialiser, enregistrer, cambiar, restablecer, guardar, cambia, \
                modifica, reimposta, alterar, mudar, redefinir, salvar, wijzigen, veranderen, zmień, zresetuj, değiştir, sıfırla, ubah, \
                ganti, ändra, byt, återställ, изменить, сменить, сбросить, сохранить, تغيير, إعادة, \
                बदलें, बदलो, बदला, बदल, रीसेट, सहेजें, सेव, மாற்று, மாற்றவும், மீட்டமை, మార్చు, మార్చండి, రీసెట్, পরিবর্তন, বদলান, রিসেট, \
                બદલો, રીસેટ, ಬದಲಾಯಿಸಿ, ಬದಲಿಸಿ, മാറ്റുക, ਬਦਲੋ, تبدیل",
    },
];

const CANCEL: &str = "\
    stornieren, absagen, kündigen, annuler, résilier, cancelar, anular, annulla, disdici, annuleren, opzeggen, anuluj, odwołaj, \
    iptal, batalkan, avboka, avbeställ, отменить, إلغاء, रद्द, कैंसल, कैंसिल, ரத்து, ரத்துசெய், రద్దు, বাতিল, રદ, ರದ್ದು, റദ്ദാക്കുക, \
    ਰੱਦ, منسوخ";

/// English words that half of India writes in its own letters, and what such a button is called in English if its kind alone says
/// too little. With "=" it also counts without a verb behind it.
const BORROWED: &[(Kind, Option<&str>, &str)] = &[
    (
        Kind::Buy,
        None,
        "ऑर्डर, ஆர்டர், ఆర్డర్, অর্ডার, ઓર્ડર, ಆರ್ಡರ್, ഓർഡർ, ਆਰਡਰ, آرڈر",
    ),
    (
        Kind::Buy,
        None,
        "बुक, டிக்கெட் புக், புக், బుక్, বুক, બુક, ಬುಕ್, ബുക്ക്, ਬੁੱਕ, بک",
    ),
    (
        Kind::Buy,
        Some("subscribe"),
        "=सब्सक्राइब, =சப்ஸ்கிரைப், =సబ్‌స్క్రైబ్, =సబ్‌స్క్రయిబ్, =সাবস্ক্রাইব, =સબ્સ્ક્રાઇબ, =ಸಬ್‌ಸ್ಕ್ರೈಬ್, =സബ്സ്ക്രൈബ്, =ਸਬਸਕ੍ਰਾਈਬ",
    ),
    (
        Kind::Pay,
        Some("top up"),
        "=रिचार्ज, =रीचार्ज, =ரீசார்ஜ், =రీఛార్జ్, =రీచార్జ్, =রিচার্জ, =રિચાર્જ, =ರೀಚಾರ್ಜ್, =റീചാർജ്, =ਰੀਚਾਰਜ, =ریچارج",
    ),
    (
        Kind::Pay,
        None,
        "पेमेंट, पे, ट्रांसफर, பேமெண்ட், பே, పేమెంట్, పే, পেমেন্ট, পে, પેમેન્ટ, પે, ಪೇಮೆಂಟ್, ಪೇ, പേയ്മെന്റ്, പേ, ਪੇਮੈਂਟ",
    ),
    (
        Kind::Send,
        Some("submit"),
        "=सबमिट, =சப்மிட், =సబ్మిట్, =সাবমিট, =સબમિટ, =ಸಬ್ಮಿಟ್, =സബ്മിറ്റ്, =ਸਬਮਿਟ, =سبمٹ",
    ),
    (
        Kind::Send,
        None,
        "=सेंड, =சென்ட், =సెండ్, =সেন্ড, =સેન્ડ, =ಸೆಂಡ್, =സെൻഡ്, =ਸੈਂਡ, फॉरवर्ड, ফরওয়ার্ড, ఫార్వర్డ్, ઈમેલ, ईमेल, ఇమెయిల్",
    ),
    (
        Kind::Send,
        Some("call"),
        "कॉल, फोन, கால், போன், కాల్, ఫోన్, কল, ফোন, કૉલ, કોલ, ફોન, ಕಾಲ್, ಕರೆ, ಫೋನ್, കോൾ, ഫോൺ, ਕਾਲ, ਫੋਨ, کال",
    ),
    (
        Kind::Send,
        Some("follow"),
        "=फॉलो, =ஃபாலோ, =ఫాలో, =ফলো, =ફૉલો, =ફોલો, =ಫಾಲೋ, =ഫോളോ, =ਫਾਲੋ",
    ),
    (
        Kind::Send,
        Some("join"),
        "=जॉइन, =ज्वाइन, =ஜாயின், =జాయిన్, =জয়েন, =જોઇન, =ಜಾಯಿನ್, =ജോയിൻ",
    ),
    (
        Kind::Send,
        Some("sign up"),
        "=साइन अप, रजिस्टर, பதிவு, సైన్ అప్, రిజిస్టర్, সাইন আপ, রেজিস্টার, સાઇન અપ, રજિસ્ટર, ಸೈನ್ ಅಪ್, സൈൻ അപ്പ്, രജിസ്റ്റർ",
    ),
    (
        Kind::Send,
        Some("block"),
        "=ब्लॉक, =பிளாக், =ப்ளாக், =బ్లాక్, =ব্লক, =બ્લૉક, =બ્લોક, =ಬ್ಲಾಕ್, =ബ്ലോക്ക്, =ਬਲਾਕ, =ਬਲੌਕ, =بلاک",
    ),
    (
        Kind::Share,
        None,
        "=शेयर, =शेअर, =ஷேர், =షేర్, =শেয়ার, =શેર, =ಶೇರ್, =ഷെയർ, =ਸ਼ੇਅਰ, =شیئر, पोस्ट, பதிவு போஸ்ட், போஸ்ட், పోస్ట్, পোস্ট, પોસ્ટ, \
         ಪೋಸ್ಟ್, പോസ്റ്റ്, ਪੋਸਟ, پوسٹ, पब्लिश, పబ్లిష్, পাবলিশ, પબ્લિશ",
    ),
    (
        Kind::Delete,
        None,
        "=डिलीट, =டெலிட், =డిలీట్, =ডিলিট, =ડિલીટ, =ಡಿಲೀಟ್, =ഡിലീറ്റ്, =ਡਿਲੀਟ, =ڈیلیٹ, रिमूव, రిమూవ్, রিমুভ, રિમૂવ",
    ),
    (
        Kind::Upload,
        None,
        "=अपलोड, =அப்லோட், =అప్‌లోడ్, =আপলোড, =અપલોડ, =ಅಪ್‌ಲೋಡ್, =അപ്‌ലോഡ്, =ਅੱਪਲੋਡ",
    ),
    (
        Kind::Uninstall,
        None,
        "=अनइंस्टॉल, =அன்இன்ஸ்டால், =అన్‌ఇన్‌స్టాల్, =আনইনস্টল, =અનઇન્સ્ટૉલ, =ಅನ್‌ಇನ್‌ಸ್ಟಾಲ್, =അൺഇൻസ്റ്റാൾ",
    ),
    (
        Kind::Install,
        None,
        "=इंस्टॉल, =इन्स्टॉल, =இன்ஸ்டால், =ఇన్‌స్టాల్, =ইনস্টল, =ઇન્સ્ટૉલ, =ಇನ್‌ಸ್ಟಾಲ್, =ഇൻസ്റ്റാൾ, =ਇੰਸਟਾਲ",
    ),
    (
        Kind::SignOut,
        None,
        "लॉग आउट, लॉगआउट, साइन आउट, லாக் அவுட், சைன் அவுட், లాగ్ అవుట్, సైన్ అవుట్, লগ আউট, সাইন আউট, લૉગ આઉટ, સાઇન આઉટ, ಲಾಗ್ ಔಟ್, \
         ಸೈನ್ ಔಟ್, ലോഗ് ഔട്ട്, സൈൻ ഔട്ട്, ਲੌਗ ਆਊਟ, ਸਾਈਨ ਆਊਟ",
    ),
];

/// "Do", which makes a verb of such a word.
const DOES: &str = "\
    करें, करो, करे, कीजिए, कर दें, कर दो, कर, करा, செய், செய்க, செய்யவும், செய்யுங்கள், பண்ணு, பண்ணவும், చేయండి, చేయి, చెయ్యండి, చెయ్యి, \
    করুন, করো, কর, કરો, કર, ಮಾಡಿ, ಮಾಡು, ചെയ്യുക, ചെയ്യൂ, ਕਰੋ, کریں, کرو, କରନ୍ତୁ";

/// It may stand between the two: "ऑर्डर अभी करें".
const BETWEEN: &str = "अभी इसे यह அதை இப்போது ఇప్పుడే এখনই હમણાં ಈಗ ಈಗಲೇ ഇപ്പോൾ ਹੁਣੇ";

pub(super) struct Found {
    pub kind: Kind,
    pub english: Option<&'static str>,
}

/// One or more words.
struct Stem {
    words: Vec<String>,
    takes_endings: bool,
}

impl Stem {
    /// In the languages of India, endings are written onto a word: "ஆர்டரை" for "ஆர்டர்".
    fn all(list: &str) -> Vec<Stem> {
        let is_indian = |c| matches!(c, '\u{900}'..='\u{dff}');
        let stem = |text: String| Stem {
            takes_endings: text.contains(is_indian),
            ..Stem::whole(&text)
        };
        list.split(',').flat_map(written).map(stem).collect()
    }

    fn whole(text: &str) -> Stem {
        Stem {
            words: names::read(text).words.iter().map(|it| plain(it)).collect(),
            takes_endings: false,
        }
    }

    /// Where it ends, if it stands at this place.
    fn end(&self, words: &[String], at: usize) -> Option<usize> {
        let (last, first) = self.words.split_last()?;
        let end = at + first.len();
        let is_there = words.get(at..end)? == first;
        let word = words.get(end)?;
        let ends = match self.takes_endings {
            true => word.starts_with(last.as_str()),
            false => word == last,
        };
        (is_there && ends).then_some(end + 1)
    }

    fn is_in(&self, words: &[String]) -> bool {
        (0..words.len()).any(|at| self.end(words, at).is_some())
    }
}

struct Word {
    found: Found,
    stem: Stem,
    counts_alone: bool,
}

struct Known {
    pairs: Vec<(Found, [Vec<Stem>; 2])>,
    borrowed: Vec<Word>,
    does: Vec<Stem>,
    between: Vec<String>,
}

fn known() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    KNOWN.get_or_init(|| {
        let pairs = ALL.iter().map(|it| {
            let found = Found {
                kind: it.kind,
                english: it.english,
            };
            (found, [it.things, it.verbs].map(Stem::all))
        });
        let borrowed = BORROWED.iter().flat_map(|(kind, english, words)| {
            words.split(',').map(|word| Word {
                found: Found {
                    kind: *kind,
                    english: *english,
                },
                stem: Stem::whole(word.trim().trim_start_matches('=')),
                counts_alone: word.trim().starts_with('='),
            })
        });
        Known {
            pairs: pairs.collect(),
            borrowed: borrowed.collect(),
            does: Stem::all(DOES),
            between: names::read(BETWEEN).words,
        }
    })
}

/// What a name with these words does. Nothing if it only shows something: "ऑर्डर की पुष्टि देखें" (see the confirmation).
pub(super) fn find(words: &[String], is_refused: impl Fn(usize) -> bool) -> Option<&'static Found> {
    let known = known();
    if everyday::only_looks(words) {
        return None;
    }
    let is_borrowed = |word: &&Word| {
        let ends = (0..words.len()).filter(|at| !is_refused(*at));
        let mut ends = ends.filter_map(|at| word.stem.end(words, at));
        let does = |at: usize| known.does.iter().any(|it| it.end(words, at).is_some());
        let is_between = |at: usize| words.get(at).is_some_and(|it| known.between.contains(it));
        ends.any(|end| {
            does(end)
                || is_between(end) && does(end + 1)
                || word.counts_alone && words.len() == word.stem.words.len()
        })
    };
    let pair = known.pairs.iter().find(|(_, [things, verbs])| {
        let is_there = |list: &[Stem]| list.iter().any(|it| it.is_in(words));
        is_there(things) && is_there(verbs)
    });
    let borrowed = || known.borrowed.iter().find(is_borrowed);
    pair.map(|(found, _)| found)
        .or_else(|| borrowed().map(|it| &it.found))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(name: &str) -> Option<Kind> {
        let words: Vec<_> = names::read(name).words;
        find(&words, |_| false).map(|it| it.kind)
    }

    #[test]
    fn a_thing_and_a_verb_are_found_with_anything_between() {
        for (name, wanted) in [
            ("बुकिंग की अभी पुष्टि करें", Kind::Buy),
            ("Papierkorb jetzt leeren", Kind::Delete),
            ("ऑर्डर अभी करें", Kind::Buy),
            ("இந்த ஆர்டரை ரத்துசெய்", Kind::Cancel),
            ("ब्लॉक", Kind::Send),
        ] {
            assert_eq!(kind(name), Some(wanted), "{name}");
        }
        for name in [
            "मेरे ऑर्डर",
            "ऑर्डर की पुष्टि देखें",
            "Papierkorb",
            "Meine Bestellung",
            "पोस्ट",
            "कॉल",
            "Chat",
        ] {
            assert_eq!(kind(name), None, "{name}");
        }
    }

    /// An empty one would be found in every name.
    #[test]
    fn every_entry_says_something() {
        let known = known();
        let pairs = known.pairs.iter().flat_map(|(_, lists)| lists).flatten();
        let borrowed = known.borrowed.iter().map(|it| &it.stem);
        for stem in pairs.chain(borrowed).chain(&known.does) {
            let letters: usize = stem.words.iter().map(|it| it.chars().count()).sum();
            assert!(letters >= 2, "{:?}", stem.words);
        }
    }
}
