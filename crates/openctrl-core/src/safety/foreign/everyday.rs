//! What is harmless in other languages: the no to a question, and the words that only open, look for or arrange something. Without
//! them, openctrl would take everything that it cannot read for the last step of whatever stands around it.

use super::super::names;
use super::{asks, is_joined, plain, sentences, written};
use std::collections::HashSet;
use std::sync::OnceLock;

/// No, keep it, back, not now, later, close. Only as the whole name.
const NO: &str = "\
    nein, nein danke, zurück, behalten, beibehalten, nicht jetzt, später, schließen, überspringen, \
    non, non merci, retour, conserver, garder, pas maintenant, plus tard, fermer, ignorer, \
    no, no gracias, volver, atrás, regresar, conservar, mantener, ahora no, más tarde, cerrar, omitir, \
    no grazie, indietro, torna indietro, mantieni, conserva, non ora, più tardi, chiudi, salta, \
    não, não obrigado, voltar, manter, agora não, mais tarde, fechar, pular, ignorar, \
    nee, nee bedankt, terug, behouden, niet nu, sluiten, overslaan, \
    nie, nie dziękuję, wstecz, wróć, zachowaj, nie teraz, później, zamknij, pomiń, \
    hayır, hayır teşekkürler, vazgeç, geri, geri dön, sakla, şimdi değil, daha sonra, kapat, atla, \
    tidak, kembali, nanti, tutup, lewati, nej, nej tack, nei, tillbaka, tilbage, tilbake, behåll, behold, inte nu, senare, \
    stäng, luk, lukk, hoppa över, \
    нет, нет спасибо, назад, оставить, не сейчас, позже, закрыть, пропустить, \
    لا, لا شكرا, رجوع, عودة, احتفاظ, الاحتفاظ, ليس الآن, لاحقا, إغلاق, تخطي, نہیں, رکھیں, واپس, بند کریں, بعد میں, \
    いいえ, 戻る, 残す, 保持, 保持する, 今はしない, 後で, あとで, 閉じる, スキップ, \
    否, 不, 不用, 返回, 保留, 暂不, 以后再说, 稍后, 关闭, 關閉, 跳过, 略過, \
    아니요, 아니오, 뒤로, 유지, 나중에, 닫기, 건너뛰기, \
    नहीं, जी नहीं, नहीं धन्यवाद, रखें, रखो, रहने दें, वापस, वापस जाएँ, वापस जाओ, पीछे, पीछे जाएँ, अभी नहीं, बाद में, बंद करें, छोड़ें, \
    नाही, नको, ठेवा, राहू द्या, मागे, परत, आता नाही, नंतर, बंद करा, \
    இல்லை, வேண்டாம், வைத்திரு, வைத்திருக்கவும், பின்செல், திரும்பு, இப்போது வேண்டாம், பிறகு, மூடு, மூடவும், \
    వద్దు, కాదు, లేదు, ఉంచు, ఉంచండి, వెనుకకు, వెనక్కి, ఇప్పుడు కాదు, తర్వాత, మూసివేయి, మూసివేయండి, \
    না, রাখুন, রেখে দিন, ফিরে যান, এখন না, পরে, বন্ধ করুন, ના, રાખો, પાછા, પાછળ, હમણાં નહીં, પછી, બંધ કરો, \
    ಇಲ್ಲ, ಬೇಡ, ಇರಿಸಿ, ಹಿಂದೆ, ಹಿಂತಿರುಗಿ, ಈಗ ಬೇಡ, ನಂತರ, ಮುಚ್ಚಿ, ഇല്ല, വേണ്ട, സൂക്ഷിക്കുക, തിരികെ, ഇപ്പോൾ വേണ്ട, പിന്നീട്, \
    ਨਹੀਂ, ਰੱਖੋ, ਵਾਪਸ, ਹੁਣ ਨਹੀਂ, ਬਾਅਦ ਵਿੱਚ, ਬੰਦ ਕਰੋ, ନା, ରଖନ୍ତୁ";

/// Nothing but no. To "Save the changes?" it loses them.
const PLAIN_NO: &str = "\
    nein, non, no, não, nee, nie, hayır, tidak, nej, nei, нет, لا, نہیں, いいえ, 否, 不, 아니요, 아니오, नहीं, जी नहीं, नाही, नको, இல்லை, \
    வேண்டாம், వద్దు, లేదు, না, ના, ಇಲ್ಲ, ಬೇಡ, ഇല്ല, വേണ്ട, ਨਹੀਂ";

/// The word for saving, as it begins in a question.
const SAVES: &str = "\
    speichern sichern enregistrer guardar salvare salvar registrare opslaan bewaren zapisać kaydet simpan menyimpan spara gemme lagre \
    сохран حفظ محفوظ 保存 存储 儲存 저장 सहेज सेव जतन சேமி సేవ్ సంరక్షి সংরক্ষণ সেভ સાચવ સેવ ಉಳಿಸ സംരക്ഷ സേവ് ਸੰਭਾਲ ਸੇਵ";

/// The way back from most questions. The same word is the yes where the question is whether to cancel something, so each has the
/// part of it that such a question holds.
const CANCEL: &[(&str, &str)] = &[
    ("abbrech", "abbrechen"),
    ("annul", "annuler, annulla, annuleren, annuller"),
    ("cancel", "cancelar"),
    ("anul", "anuluj"),
    ("iptal", "iptal, iptal et"),
    ("batal", "batal, batalkan"),
    ("avbr", "avbryt, avbryta"),
    ("отмен", "отмена, отменить"),
    ("لغاء", "إلغاء, الغاء"),
    ("منسوخ", "منسوخ کریں"),
    ("キャンセル", "キャンセル, キャンセルする"),
    ("中止", "中止, 中止する"),
    ("取消", "取消"),
    ("취소", "취소, 취소하기"),
    ("रद्द", "रद्द करें, रद्द करो, रद्द करा, रद्द"),
    ("कैंस", "कैंसल करें, कैंसिल करें, कैंसल, कैंसिल"),
    ("ரத்து", "ரத்துசெய், ரத்து செய், ரத்து, ரத்துசெய்யவும்"),
    ("రద్దు", "రద్దు చేయి, రద్దు చేయండి, రద్దు"),
    ("বাতিল", "বাতিল, বাতিল করুন, বাতিল করো"),
    ("રદ", "રદ કરો, રદ"),
    ("ರದ್ದು", "ರದ್ದುಮಾಡಿ, ರದ್ದು ಮಾಡಿ, ರದ್ದುಗೊಳಿಸಿ, ರದ್ದು"),
    ("റദ്ദാക്ക", "റദ്ദാക്കുക, റദ്ദാക്കൂ"),
    ("ਰੱਦ", "ਰੱਦ ਕਰੋ, ਰੱਦ"),
    ("ବାତିଲ", "ବାତିଲ କରନ୍ତୁ"),
];

/// They show something. Beside them, the word for an order or a payment is only a thing: "Bestellung ansehen".
const LOOKS: &str = "\
    anzeigen ansehen anschauen zeigen suchen verfolgen öffnen voir afficher consulter suivre rechercher chercher ouvrir ver mostrar \
    consultar buscar rastrear abrir vedi mostra visualizza cerca traccia apri visualizar pesquisar bekijken weergeven tonen zoeken \
    volgen openen zobacz pokaż szukaj śledź otwórz göster görüntüle izle ara aç lihat tampilkan lacak cari buka visa sök spåra öppna \
    показать посмотреть просмотреть отследить найти открыть عرض بحث تتبع فتح دیکھیں تلاش کھولیں \
    देखें देखो देखे दिखाएं दिखाओ खोजें खोजो ढूंढें खोलें खोलो ट्रैक पहा दाखवा शोधा उघडा \
    பார் பார்க்க பார்க்கவும் காட்டு தேடு திற திறக்கவும் கண்காணி చూడండి చూడు చూపించు వెతకండి వెతుకు తెరువు తెరవండి ట్రాక్ \
    দেখুন দেখান খুঁজুন খুলুন ট্র্যাক જુઓ બતાવો શોધો ખોલો ટ્રૅક ನೋಡಿ ವೀಕ್ಷಿಸಿ ತೋರಿಸಿ ಹುಡುಕಿ ತೆರೆಯಿರಿ ಟ್ರ್ಯಾಕ್ \
    കാണുക കാണിക്കുക തിരയുക തുറക്കുക ട്രാക്ക് ਦੇਖੋ ਵੇਖੋ ਦਿਖਾਓ ਖੋਜੋ ਲੱਭੋ ਖੋਲ੍ਹੋ";

/// They work on something that can be changed back, and send, pay and delete nothing. A name that begins or ends with one of them
/// is harmless if it has no word that counts.
const WORKS: &str = "\
    bearbeiten umbenennen archivieren markieren kopieren drucken herunterladen sortieren filtern auswählen wählen ändern hinzufügen \
    einlösen anwenden abspielen vergrößern einkaufen hilfe details mehr einstellungen speichern warenkorb kasse \
    modifier renommer archiver copier imprimer télécharger trier filtrer sélectionner choisir changer ajouter appliquer lire aide \
    détails plus paramètres achats enregistrer panier \
    editar renombrar archivar copiar imprimir descargar ordenar filtrar seleccionar elegir cambiar modificar añadir agregar aplicar \
    reproducir ayuda detalles más ajustes comprando guardar carrito cesta \
    modifica rinomina archivia copia stampa scarica filtra seleziona scegli cambia aggiungi applica riproduci aiuto dettagli \
    altro impostazioni acquisti salva carrello \
    renomear arquivar baixar selecionar escolher alterar mudar adicionar reproduzir ajuda detalhes mais configurações salvar carrinho \
    bewerken hernoemen archiveren kopiëren afdrukken downloaden sorteren filteren selecteren kiezen wijzigen toevoegen toepassen \
    afspelen instellingen winkelen opslaan winkelwagen winkelmandje \
    edytuj archiwizuj kopiuj drukuj pobierz sortuj filtruj wybierz zmień dodaj zastosuj odtwórz pomoc szczegóły więcej ustawienia \
    zapisz koszyka koszyk düzenle arşivle kopyala yazdır indir sırala filtrele seç değiştir ekle uygula oynat yardım ayrıntılar ayarlar \
    kaydet sepete edit ubah arsipkan salin cetak unduh urutkan pilih tambah tambahkan terapkan putar bantuan pengaturan simpan keranjang \
    redigera arkivera kopiera hämta sortera filtrera välj ändra lägg spela hjälp inställningar spara varukorgen kundvagn \
    изменить редактировать переименовать архивировать копировать печать скачать сортировать выбрать добавить применить \
    воспроизвести помощь подробнее настройки сохранить \
    تعديل تحرير أرشفة نسخ طباعة تنزيل فرز تصفية اختيار تغيير إضافة أضف تطبيق تشغيل مساعدة حفظ السلة \
    ترمیم تبدیل شامل محفوظ ڈاؤن منتخب \
    बदलें बदलो चुनें चुनो लगाएं लगाओ जोड़ें जोड़ो डालें डालो चलाएं चलाओ सुनें पढ़ें सहेजें सेव संपादित एडिट तारांकित आर्काइव संग्रहीत कॉपी \
    प्रिंट डाउनलोड सर्च फिल्टर क्रमबद्ध सॉर्ट रीनेम ज़ूम मदद सहायता सेटिंग कार्ट खरीदारी फोटो तस्वीर \
    बदला निवडा जोडा लावा वाचा ऐका जतन मदत चित्र \
    மாற்று மாற்றவும் திருத்து தேர்ந்தெடு சேர் சேர்க்கவும் நகலெடு அச்சிடு பதிவிறக்கு மறுபெயரிடு காப்பகப்படுத்து படி வடிகட்டு பயன்படுத்து சேமி உதவி \
    அமைப்புகள் படம் புகைப்படம் \
    మార్చండి మార్చు సవరించు సవరించండి ఎంచుకోండి జోడించు జోడించండి కాపీ ముద్రించు డౌన్‌లోడ్ ఆర్కైవ్ వర్తింపజేయి సేవ్ సహాయం సెట్టింగ్‌లు ఫోటో చిత్రం \
    পরিবর্তন বদলান সম্পাদনা বাছুন নির্বাচন যোগ কপি মুদ্রণ ডাউনলোড আর্কাইভ প্রয়োগ সংরক্ষণ সেভ সাহায্য সেটিংস ছবি \
    બદલો સંપાદિત પસંદ ઉમેરો કૉપિ પ્રિન્ટ ડાઉનલોડ આર્કાઇવ લાગુ સાચવો મદદ ફોટો \
    ಬದಲಾಯಿಸಿ ಸಂಪಾದಿಸಿ ಆಯ್ಕೆಮಾಡಿ ಸೇರಿಸಿ ನಕಲಿಸಿ ಡೌನ್‌ಲೋಡ್ ಅನ್ವಯಿಸಿ ಉಳಿಸಿ ಸಹಾಯ ಚಿತ್ರ \
    മാറ്റുക തിരുത്തുക എഡിറ്റ് തിരഞ്ഞെടുക്കുക ചേർക്കുക പകർത്തുക ഡൗൺലോഡ് പ്രയോഗിക്കുക സംരക്ഷിക്കുക സഹായം ചിത്രം \
    ਬਦਲੋ ਸੋਧੋ ਚੁਣੋ ਜੋੜੋ ਕਾਪੀ ਡਾਊਨਲੋਡ ਲਾਗੂ ਸੰਭਾਲੋ ਮਦਦ ਤਸਵੀਰ";

/// The same in the languages that write no spaces. They count anywhere in a name.
const JOINED: &str = "\
    開く 表示 見る 検索 編集 名前を変更 アーカイブ コピー 印刷 ダウンロード 並べ替え 絞り込み 選択 変更 追加 適用 再生 詳細 ヘルプ スター カート 保存 \
    打开 打開 查看 显示 顯示 搜索 搜尋 编辑 編輯 重命名 归档 封存 复制 複製 打印 列印 下载 下載 排序 筛选 篩選 选择 選擇 更改 修改 添加 新增 应用 \
    播放 详情 帮助 购物车 購物車 存储 儲存 \
    열기 보기 표시 검색 편집 이름 보관 복사 인쇄 다운로드 정렬 필터 선택 변경 추가 적용 재생 자세히 도움말 장바구니 저장";

/// "करें" and its kin stand behind the word that says what happens.
const DOES: &str = "करें करो करा করুন કરો ਕਰੋ செய் செய்யவும் చేయండి చేయి ಮಾಡಿ ചെയ്യുക کریں";

struct Known {
    no: HashSet<String>,
    /// The part that a question holds, and the names.
    cancel: Vec<(String, HashSet<String>)>,
    looks: HashSet<String>,
    works: HashSet<String>,
    /// The verbs at the end, as they are left by reading.
    does: Vec<Vec<String>>,
}

/// Some letters get lost in reading, so a name of several words is compared as one.
fn joined(text: &str) -> String {
    names::read(&text.to_lowercase()).words.concat()
}

fn known() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    let whole = |list: &str| list.split(',').map(joined).collect();
    // Here the capital letters count as well, because a name was read before it comes here.
    let words = |list: &str| {
        let all = list.split_whitespace().flat_map(written);
        all.map(|word| names::read(&word).words.concat()).collect()
    };
    KNOWN.get_or_init(|| Known {
        no: whole(NO),
        cancel: CANCEL
            .iter()
            .map(|(part, names)| (part.to_string(), whole(names)))
            .collect(),
        looks: words(LOOKS),
        works: words(WORKS),
        does: DOES
            .split_whitespace()
            .map(|word| names::read(word).words)
            .collect(),
    })
}

/// "Nein" and "रद्द करें". Nothing happens then. `asked` are the sentences that stand around it, because "Cancel" below "Cancel the
/// order?" is the yes.
pub(in crate::safety) fn says_no<'a>(name: &str, mut asked: impl Iterator<Item = &'a str>) -> bool {
    let name = joined(name);
    let known = known();
    let cancels = known.cancel.iter().find(|(_, names)| names.contains(&name));
    match cancels {
        Some((part, _)) => !asked.any(|text| text.to_lowercase().contains(part.as_str())),
        None => known.no.contains(&name),
    }
}

pub(in crate::safety) fn is_plain_no(name: &str) -> bool {
    static PLAIN: OnceLock<HashSet<String>> = OnceLock::new();
    let plain = PLAIN.get_or_init(|| PLAIN_NO.split(',').map(joined).collect());
    plain.contains(&joined(name))
}

/// "Möchten Sie die Änderungen speichern?"
pub(in crate::safety) fn asks_to_save(text: &str) -> bool {
    sentences(text).filter(|it| asks(it)).any(|sentence| {
        let small = sentence.to_lowercase();
        SAVES.split_whitespace().any(|it| small.contains(it))
    })
}

/// "В корзину" and "Добавить в корзину". "Переместить" (move) and "очистить" (empty) are never said of a cart.
pub(in crate::safety) fn puts_into_the_cart(name: &str) -> bool {
    const RUSSIAN: [&str; 3] = ["в корзину", "добавить в корзину", "положить в корзину"];
    let name = joined(name);
    RUSSIAN.iter().any(|it| joined(it) == name)
}

/// Whether one of these words only shows something.
pub(super) fn only_looks(words: &[String]) -> bool {
    has_one_of(&known().looks, words, |_| true)
}

pub(in crate::safety) fn only_shows(name: &str) -> bool {
    let words = names::read(&name.to_lowercase()).words;
    only_looks(&words.iter().map(|word| plain(word)).collect::<Vec<_>>())
}

/// "पता बदलें" and "Archivieren", for a name that has no word that counts.
pub(in crate::safety) fn is_harmless(name: &str) -> bool {
    let words = names::read(&name.to_lowercase()).words;
    let words: Vec<_> = words.iter().map(|word| plain(word)).collect();
    if name.contains(is_joined) {
        let name = words.concat();
        return JOINED.split_whitespace().any(|it| name.contains(it));
    }
    let known = known();
    let mut rest = words.as_slice();
    if let Some(verb) = known.does.iter().find(|it| words.ends_with(it)) {
        rest = &words[..words.len() - verb.len()];
    }
    let count = rest.len();
    only_looks(&words) || has_one_of(&known.works, rest, |(from, to)| from == 0 || to == count)
}

/// Some words are read as several, so up to four of them are compared as one.
fn has_one_of(
    list: &HashSet<String>,
    words: &[String],
    fits: impl Fn((usize, usize)) -> bool,
) -> bool {
    const LONGEST: usize = 4;
    let ends = |from: usize| (from + 1..=words.len().min(from + LONGEST)).map(move |to| (from, to));
    let mut parts = (0..words.len()).flat_map(ends);
    parts.any(|(from, to)| fits((from, to)) && list.contains(&words[from..to].concat()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_is_a_no_unless_the_question_is_whether_to_cancel() {
        let delete = ["क्या आप यह फ़ाइल हटाना चाहते हैं?"];
        let cancel = ["क्या आप यह ऑर्डर रद्द करना चाहते हैं?"];
        assert!(says_no("रद्द करें", delete.into_iter()));
        assert!(!says_no("रद्द करें", cancel.into_iter()));
        assert!(says_no("नहीं", cancel.into_iter()));
        assert!(!says_no("हाँ", delete.into_iter()));
    }

    #[test]
    fn everyday_words_are_harmless_and_what_goes_on_is_not() {
        for name in [
            "पता बदलें",
            "Farbe ändern",
            "முகவரியை மாற்று",
            "आर्काइव करें",
            "検索する",
            "கார்ட்டில் சேர்",
        ] {
            assert!(is_harmless(name), "{name}");
        }
        for name in [
            "",
            "Weiter",
            "जारी रखें",
            "पुष्टि करें",
            "हाँ",
            "தொடரவும்",
            "次へ",
            "Continuer",
        ] {
            assert!(!is_harmless(name), "{name}");
        }
    }
}
