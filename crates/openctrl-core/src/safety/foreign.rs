//! What buttons in other languages do. Many pages say that they are in English and are not.
//!
//! The lists hold what systems, shops and mail apps write on such buttons. What is missing here is pressed without a question,
//! also in safe mode, unless a total, a message that is ready to go or the sentence of a dialog stands beside it. So whoever finds
//! a common word that is missing adds it.

mod everyday;
mod pairs;
mod told;

use super::meaning::Kind;
use super::names::{self, Name};
pub(super) use everyday::{
    asks_to_save, is_harmless, is_plain_no, only_shows, puts_into_the_cart, says_no,
};
use std::collections::HashMap;
use std::sync::OnceLock;
pub(super) use told::{announces, asks, sentences, will_happen};

/// `=` counts only as the whole name, because the same word is harmless beside others. The first one that fits counts.
const WORDS: &[(Option<Kind>, &str)] = &[
    // Here "no" can only belong to the word behind it.
    (None, "no permitir, non consentire, nao permitir"),
    // Everything is still there without the filter.
    (
        None,
        "filter entfernen, filter löschen, filter zurücksetzen, supprimer le filtre, supprimer les filtres, effacer les filtres, \
         retirer le filtre, eliminar filtro, eliminar filtros, quitar filtro, quitar filtros, borrar filtros, rimuovi filtro, \
         rimuovi filtri, cancella filtri, remover filtro, remover filtros, limpar filtros, filter verwijderen, filters verwijderen, \
         удалить фильтр, фильтр удалить, फ़िल्टर हटाएं, फ़िल्टर साफ़ करें, வடிப்பானை நீக்கு, வடிப்பான்களை நீக்கு, フィルターを削除, 删除筛选",
    ),
    (
        Some(Kind::Discard),
        "nicht speichern, nicht sichern, verwerfen, ne pas enregistrer, no guardar, descartar, non salvare, non registrare, \
         nao salvar, nao guardar, niet bewaren, niet opslaan, nie zapisuj, kaydetme, spara inte, jangan simpan, не сохранять, \
         عدم الحفظ, عدم حفظ, 保存しない, 変更を破棄, 不保存, 不存储, 不儲存, 放弃更改, 저장 안 함, 저장하지 않음, सेव न करें, सेव मत करें, \
         न सहेजें, सहेजें नहीं, जतन करू नका, সংরক্ষণ করবেন না, সেভ করবেন না, સાચવશો નહીં, ਨਾ ਸੰਭਾਲੋ, சேமிக்க வேண்டாம், సేవ్ చేయవద్దు, \
         ಉಳಿಸಬೇಡಿ, സംരക്ഷിക്കരുത്",
    ),
    (
        Some(Kind::Uninstall),
        "deinstallieren, desinstaller, desinstalar, disinstalla, verwijder app, odinstaluj, kaldir, avinstallera, удалить программу, \
         إلغاء التثبيت, アンインストール, 卸载, 解除安裝, 제거, अनइंस्टॉल करें, நிறுவல் நீக்கு",
    ),
    (
        Some(Kind::Cancel),
        "stornieren, kundigen, abbestellen, resilier, annuler la commande, annuler la reservation, cancelar pedido, \
         cancelar reserva, cancelar suscripcion, cancelar assinatura, annulla ordine, отменить заказ, إلغاء الطلب, 注文をキャンセル, \
         予約をキャンセル, 解約する, 取消订单, 取消订阅, 주문 취소, 예약 취소, ऑर्डर रद्द करें, बुकिंग रद्द करें, ऑर्डर कैंसल करें, ஆர்டரை ரத்துசெய்",
    ),
    // Before the words for sending, because of "send money".
    (
        Some(Kind::Pay),
        "bakiye yükle, bezahlen, zahlen, uberweisen, payer, virer, pagar, transferir, paga, bonifico, betalen, zaplac, odeme, bayar, betala, \
         оплатить, перевести деньги, ادفع, دفع, 支払う, 支払いを確定, 振り込む, 付款, 支付, 转账, 결제, 송금, भुगतान करें, पेमेंट करें, \
         भुगतान करो, पैसे भेजें, पैसे भेजो, पैसे दें, पैसे चुकाएं, चुकाएं, पैसे जमा करें, दान करें, पैसे भरा, पैसे पाठवा, पैसे द्या, পেমেন্ট করুন, টাকা পাঠান, ચૂકવો, ચુકવણી કરો, પૈસા મોકલો, ਭੁਗਤਾਨ ਕਰੋ, ਪੈਸੇ ਭੇਜੋ, பணம் செலுத்து, பணம் செலுத்தவும், செலுத்து, பணம் அனுப்பு, பணம் கட்டு, \
         చెల్లించండి, చెల్లించు, డబ్బు పంపండి, ಪಾವತಿಸಿ, ಪಾವತಿಸು, ಪಾವತಿ ಮಾಡಿ, ಹಣ ಕಳುಹಿಸಿ, പണമടയ്ക്കുക, പണം അയയ്ക്കുക, പണം നൽകുക",
    ),
    (
        Some(Kind::Send),
        "senden, absenden, abschicken, versenden, verschicken, anrufen, envoyer, appeler, enviar, llamar, ligar, invia, chiama, \
         verzenden, versturen, bellen, wyslij, zadzwon, gonder, kirim, skicka, отправить, позвонить, إرسال, أرسل, اتصال, 送信, \
         電話をかける, 发送, 發送, 傳送, 呼叫, 보내기, 전송, 통화하기, भेजें, भेजो, भेजिए, भेज दें, सेंड करें, कॉल करें, पाठवा, পাঠান, কল করুন, \
         મોકલો, ਭੇਜੋ, அனுப்பு, அனுப்பவும், அனுப்புக, அழை, పంపండి, పంపు, ಕಳುಹಿಸಿ, ಕಳುಹಿಸು, അയയ്ക്കുക, അയക്കുക, ପଠାନ୍ତୁ, بھیجیں",
    ),
    (
        Some(Kind::Buy),
        "kaufen, bestellen, buchen, acheter, commander, reserver, comprar, realizar pedido, hacer pedido, fazer pedido, acquista, \
         compra ora, ordina, prenota, kopen, kup, zamow, zarezerwuj, reserveren, nu boeken, satin al, siparişi ver, rezervasyon yap, rezerve et, siparis ver, beli, pesan sekarang, kop, boka, купить, забронировать, заказать, \
         оформить заказ, شراء, اشتر, اطلب, 購入, 注文を確定, 注文する, 予約する, 购买, 購買, 下单, 提交订单, 구매, 주문하기, 예약하기, खरीदें, \
         खरीदो, खरीद लें, ऑर्डर करें, ऑर्डर दें, बुक करें, आरक्षित करें, आरक्षण करें, खरेदी करा, विकत घ्या, आरक्षित करा, কিনুন, অর্ডার করুন, ખરીદો, ਖਰੀਦੋ, வாங்கு, வாங்குங்கள், வாங்கவும், \
         ஆர்டர் செய், முன்பதிவு செய், கொள்முதல் செய், కొనండి, కొను, కొనుగోలు చేయండి, ಖರೀದಿಸಿ, ಖರೀದಿಸು, വാങ്ങുക, വാങ്ങൂ, କିଣନ୍ତୁ, خریدیں",
    ),
    (
        Some(Kind::Delete),
        "loschen, entfernen, papierkorb entleeren, in den papierkorb, dans la corbeille, a la corbeille, a la papelera, \
         nel cestino, para o lixo, para a lixeira, para a reciclagem, naar prullenmand, naar de prullenmand, do kosza, \
         cop kutusuna tasi, i papperskorgen, переместить в корзину, в корзину, نقل إلى سلة المهملات, ゴミ箱に入れる, 移到废纸篓, \
         移至废纸篓, 丟到垃圾桶, 휴지통으로 이동, supprimer, effacer, retirer, vider la corbeille, eliminar, borrar, quitar, vaciar papelera, \
         excluir, apagar, remover, esvaziar lixeira, elimina, cancella, rimuovi, svuota cestino, verwijderen, prullenmand legen, usun, skasuj, sil, \
         hapus, radera, ta bort, slett, slet, удалить, очистить корзину, حذف, احذف, مسح, 削除, ゴミ箱を空にする, 删除, 刪除, 移除, 清空, \
         삭제, 휴지통 비우기, हटाएं, हटाओ, हटा दें, हटा दो, मिटाएं, मिटाओ, मिटा दें, मिटा दो, डिलीट करें, डिलीट करो, हटवा, काढून टाका, पुसून टाका, মুছুন, \
         মুছে ফেলুন, ডিলিট করুন, অপসারণ করুন, કાઢી નાખો, દૂર કરો, ભૂંસી નાખો, ਮਿਟਾਓ, ਹਟਾਓ, நீக்கு, நீக்கவும், நீக்குக, அழி, அழிக்கவும், அகற்று, அகற்றவும், తొలగించండి, తొలగించు, తీసివేయి, తీసివేయండి, ಅಳಿಸಿ, ಅಳಿಸು, ತೆಗೆದುಹಾಕಿ, \
         ഇല്ലാതാക്കുക, നീക്കംചെയ്യുക, നീക്കം ചെയ്യുക, ഡിലീറ്റ് ചെയ്യുക, حذف کریں",
    ),
    (
        Some(Kind::Replace),
        "ersetzen, uberschreiben, remplacer, ecraser, reemplazar, sobrescribir, sostituisci, sovrascrivi, substituir, vervang, \
         vervangen, zastap, =degistir, ersatt, заменить, استبدال, 置き換え, 上書き, 替换, 取代, 覆盖, 대치, 바꾸기, 덮어쓰기, =बदलें, \
         प्रतिस्थापित करें, =மாற்று, =మార్చు, =ಬದಲಿಸಿ",
    ),
    (
        Some(Kind::Allow),
        "erlauben, zulassen, autoriser, permitir, consenti, toestaan, zezwol, izin ver, tillat, разрешить, سماح, السماح, 許可, 允许, \
         允許, 허용, अनुमति दें, অনুমতি দিন, அனுமதி, అనుమతించు, അനുവദിക്കുക",
    ),
    // "Do not use macros" has the same words as "use macros" in it.
    (None, "매크로 사용 안 함, 콘텐츠 사용 안 함"),
    (
        Some(Kind::Inside),
        "inhalt aktivieren, inhalte aktivieren, makros aktivieren, activer le contenu, activer les macros, habilitar contenido, \
         habilitar el contenido, habilitar macros, habilitar las macros, abilita contenuto, abilita contenuti, abilita macro, \
         attiva macro, habilitar conteudo, ativar conteudo, ativar macros, inhoud inschakelen, macros inschakelen, \
         wlacz zawartosc, wlacz makra, icerigi etkinlestir, makrolari etkinlestir, aktivera innehall, aktivera innehallet, \
         aktivera makron, включить содержимое, включить макросы, تمكين المحتوى, تمكين وحدات الماكرو, コンテンツの有効化, マクロを有効, \
         启用内容, 启用宏, 啟用內容, 啟用巨集, 콘텐츠 사용, 매크로 사용, 매크로 포함, सामग्री सक्षम करें, मैक्रो सक्षम करें, உள்ளடக்கத்தை இயக்கு, \
         மேக்ரோக்களை இயக்கு",
    ),
    (
        Some(Kind::Power),
        "neu starten, neustarten, herunterfahren, redemarrer, eteindre, reiniciar, riavvia, spegni, opnieuw opstarten, \
         uruchom ponownie, yeniden baslat, starta om, перезагрузить, выключить компьютер, إعادة التشغيل, إيقاف التشغيل, 再起動, \
         シャットダウン, 重新启动, 重新開機, 重启, 关机, 關機, 재시동, 다시 시작, 시스템 종료, रीस्टार्ट करें, पुनः आरंभ करें, शट डाउन करें, மறுதொடக்கம்",
    ),
    (
        Some(Kind::Install),
        // "Installer" is also what somebody downloads in English.
        "installieren, =installer, installer lapplication, installer maintenant, instalar, installa, installeren, zainstaluj, \
         yukle, установить, تثبيت, インストール, 安装, 安裝, 설치, इंस्टॉल करें, इंस्टॉल करो, ইনস্টল করুন, நிறுவு, ఇన్‌స్టాల్ చేయండి",
    ),
    (
        Some(Kind::Run),
        "ausfuhren, executer, ejecutar, esegui, executar, uitvoeren, uruchom, calistir, запустить, تشغيل البرنامج, 実行, 运行, 執行, 실행",
    ),
    (
        Some(Kind::Upload),
        "hochladen, televerser, загрузить файл, アップロード, 上传, 上傳, 업로드, अपलोड करें, பதிவேற்று",
    ),
    (
        Some(Kind::Share),
        "teilen, freigeben, veroffentlichen, partager, publier, compartir, compartilhar, publicar, condividi, pubblica, delen, \
         udostepnij, paylas, bagikan, =dela, поделиться, опубликовать, مشاركة, نشر, 共有, 公開する, 投稿する, 分享, 共享, 发布, 發佈, 공유, \
         게시, posten, publiceren, opublikuj, yayinla, terbitkan, publicera, शेयर करें, साझा करें, पोस्ट करें, प्रकाशित करें, प्रकाशित करा, শেয়ার করুন, શેર કરો, பகிர், பகிரவும், இடுகையிடு, பதிவிடு, வெளியிடு, షేర్ చేయండి, ప్రచురించు, ప్రచురించండి, প্রকাশ করুন, પ્રકાશિત કરો, ಪ್ರಕಟಿಸಿ, പ്രസിദ്ധീകരിക്കുക, ಹಂಚಿಕೊಳ್ಳಿ, പങ്കിടുക",
    ),
    (
        Some(Kind::SignOut),
        "abmelden, se deconnecter, deconnexion, cerrar sesion, encerrar sessao, disconnetti, uitloggen, afmelden, wyloguj, \
         oturumu kapat, logga ut, выйти, تسجيل الخروج, ログアウト, サインアウト, 退出登录, 登出, 로그아웃, लॉग आउट करें, लॉगआउट करें, \
         साइन आउट करें, வெளியேறு",
    ),
];

/// They go on with whatever stands there.
const GOES_ON: &str = "\
    weiter, bestatigen, valider, continuer, continuar, confirmar, conferma, continua, doorgaan, bevestigen";

/// Some kinds say too little about a button, so these have the name that it has in English.
const NAMED: &[(Kind, &str, &str)] = &[
    (
        Kind::Send,
        "submit",
        "einreichen, übermitteln, soumettre, transmettre, submeter, indienen, inzenden, prześlij, złóż wniosek, ajukan, \
         подать заявку, تقديم, إرسال الطلب, 提出, 申し込む, 提交, 제출, 신청하기, \
         जमा करें, जमा करो, प्रस्तुत करें, दाखिल करें, आवेदन करें, सादर करा, जमा करा, अर्ज करा, \
         சமர்ப்பி, சமர்ப்பிக்க, சமர்ப்பிக்கவும், விண்ணப்பி, விண்ணப்பிக்கவும், సమర్పించు, సమర్పించండి, దరఖాస్తు చేయండి, \
         জমা দিন, জমা দাও, দাখিল করুন, আবেদন করুন, જમા કરો, રજૂ કરો, અરજી કરો, ಸಲ್ಲಿಸಿ, ಸಲ್ಲಿಸು, ಅರ್ಜಿ ಸಲ್ಲಿಸಿ, സമർപ്പിക്കുക, സമർപ്പിക്കൂ, \
         ਜਮ੍ਹਾਂ ਕਰੋ, ਜਮ੍ਹਾ ਕਰੋ, ਅਰਜ਼ੀ ਦਿਓ, جمع کریں, ଦାଖଲ କରନ୍ତୁ",
    ),
    (
        Kind::Send,
        "join",
        "beitreten, gruppe beitreten, teilnehmen, rejoindre, adhérer, participer, unirse, unirme, únete, unisciti, partecipa, \
         aderisci, participar, entrar no grupo, deelnemen, dołącz, katıl, gabung, bergabung, gå med, присоединиться, вступить, \
         انضمام, انضم, 参加する, 参加, 加入群, 加入会议, 加入會議, 참여, 참가, \
         शामिल हों, जुड़ें, सामील व्हा, குழுவில் சேர், இணையவும், చేరండి, যোগ দিন, જોડાઓ, ಸೇರಿಕೊಳ್ಳಿ, ചേരുക, ਸ਼ਾਮਲ ਹੋਵੋ, شامل ہوں",
    ),
    (
        Kind::Send,
        "follow",
        "=folgen, =suivre, =seguir, =segui, =volgen, =obserwuj, takip et, =ikuti, =följ, =متابعة, フォローする, =关注, =關注, =팔로우, \
         अनुसरण करें, பின்தொடர், பின்தொடரவும், అనుసరించు, అనుసరించండి, অনুসরণ করুন, અનુસરો, ಅನುಸರಿಸಿ, പിന്തുടരുക",
    ),
    (
        Kind::Send,
        "call",
        "फोन लगाएं, कॉल लगाएं, फोन लावा, ফোন দিন, കോൾ വിളിക്കുക, വിളിക്കുക, വിളിക്കൂ, ಕರೆಮಾಡಿ, ಕರೆ ಮಾಡಿ, ਫ਼ੋਨ ਲਗਾਓ",
    ),
    (
        Kind::Send,
        "sign up",
        "registrieren, konto erstellen, sinscrire, créer un compte, registrarse, regístrate, crear cuenta, iscriviti, registrati, \
         crea account, criar conta, cadastrar se, inscrever se, registreren, account maken, zarejestruj się, załóż konto, kayıt ol, \
         hesap oluştur, buat akun, =daftar, registrera, skapa konto, зарегистрироваться, создать аккаунт, إنشاء حساب, 新規登録, 会員登録, \
         アカウントを作成, 注册, 註冊, 회원가입, 가입하기, खाता बनाएं, अकाउंट बनाएं, पंजीकरण करें, नोंदणी करा, கணக்கை உருவாக்கு, பதிவு செய், \
         ఖాతా సృష్టించు, ఖాతాను సృష్టించండి, నమోదు చేయండి, অ্যাকাউন্ট তৈরি করুন, নিবন্ধন করুন, ખાતું બનાવો, નોંધણી કરો, ಖಾತೆ ರಚಿಸಿ, ನೋಂದಾಯಿಸಿ, \
         അക്കൗണ്ട് സൃഷ്ടിക്കുക, രജിസ്റ്റർ ചെയ്യുക",
    ),
    (
        Kind::Send,
        "block",
        "blockieren, =sperren, kontakt sperren, nutzer sperren, bloquer, bloquear, blocca, blokkeren, zablokuj, engelle, blokir, \
         blockera, заблокировать, =حظر, ブロックする, =ブロック, 屏蔽, 拉黑, 封鎖, 차단, अवरुद्ध करें, अवरोधित करें, अवरोधित करा, \
         தடு, தடுக்கவும், தடைசெய், నిరోధించు, నిరోధించండి, অবরুদ্ধ করুন, અવરોધિત કરો, ನಿರ್ಬಂಧಿಸಿ, ನಿರ್ಬಂಧಿಸು, തടയുക",
    ),
    (
        Kind::Buy,
        "subscribe",
        "abonnieren, sabonner, suscribirse, suscribirme, suscríbete, abbonati, assinar, subscrever, abonneren, subskrybuj, abone ol, \
         berlangganan, prenumerera, подписаться, оформить подписку, اشتراك, اشترك, 定期購読, 订阅, 訂閱, 구독, \
         सदस्यता लें, सदस्य बनें, सदस्यत्व घ्या, சந்தா சேர், குழுசேர், உறுப்பினராகு, సభ్యత్వం పొందండి, সদস্যতা নিন, સભ્યપદ લો, ಚಂದಾದಾರರಾಗಿ, \
         വരിക്കാരാകുക",
    ),
    (
        Kind::Pay,
        "top up",
        "guthaben aufladen, konto aufladen, recharger le compte, recharger mon compte, recharger le crédit, recargar saldo, \
         recargar móvil, hacer una recarga, ricarica credito, ricarica telefono, fazer recarga, recarregar celular, opwaarderen, \
         doładuj, isi ulang, isi pulsa, пополнить, チャージする, 充值, 儲值, 충전하기",
    ),
    (
        Kind::Allow,
        "change password",
        "パスワードを変更, パスワード変更, 修改密码, 更改密码, 變更密碼, 重置密码, 비밀번호 변경",
    ),
];

/// What a person accepts, signs in to or switches, and what else an entry of a list may do in plain letters. Only for a decision model,
/// which gets none of it: for the other rules these words are as good as unknown, and there a wrong one would be a question more.
const SETS: &str = "\
    akzeptieren, annehmen, zustimmen, einverstanden, anmelden, einloggen, registrieren, aktivieren, deaktivieren, einschalten, \
    ausschalten, zahlungspflichtig, accepter, jaccepte, se connecter, connexion, sidentifier, sinscrire, activer, desactiver, allumer, \
    eteindre, aceptar, acepto, iniciar sesion, registrarse, activar, desactivar, encender, apagar, finalizar compra, realizar pago, \
    aceitar, entrar, iniciar sessao, ativar, desativar, ligar, desligar, finalizar pedido, accetta, accedi, registrati, attiva, \
    disattiva, accendi, accepteren, akkoord, inloggen, aanmelden, betaal, inschakelen, uitschakelen, aanzetten, uitzetten, akceptuj, \
    zgadzam sie, zaloguj, wlacz, wylacz, kabul et, giris yap, kaydol, etkinlestir, godkann, logga in, aktivera, inaktivera, godkend, \
    accepter, log ind, betal, taend, sluk, godta, logg inn, setuju, terima, masuk, daftar, aktifkan, nonaktifkan, nyalakan, matikan, \
    bayar, kirimkan, prijmout, prihlasit, odeslat, koupit, smazat, zaplatit, zapnout, vypnout, prihvati, prijava, obrisi, posalji, \
    kupi, plati, ukljuci, iskljuci, hyvaksy, kirjaudu, maksa, poista, laheta, osta, elfogadom, bejelentkezes, kuldes, torles, \
    fizetes, accepta, autentificare, sterge, trimite, plateste, \
    bhejo, bhej do, bhejen, bhejiye, kharido, kharid lo, khareedo, kharidein, hatao, hata do, hataen, mitao, mita do, bhugtan karo, \
    bhugtan karein, paise bhejo, swikar karo, swikar karein, manzoor karo, login karo, chalu karo, band karo, chalu karein, \
    band karein, on karo, off karo, anuppu, anuppavum, vaangu, vaangavum, neekku, azhi, yetrukkol, panam seluthu, podu, anai, \
    niruthu, pampu, kaluhisu, pathva, pathao, kinun, moklo, kharida, kharidi karo";

/// Whether it says one of those.
pub(super) fn sets_something(name: &Name) -> bool {
    static ALL: OnceLock<Vec<Vec<String>>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let words = |text: &str| names::read(text).words;
        SETS.split(',').map(words).collect()
    });
    let is_there = |words: &Vec<String>| name.words.windows(words.len()).any(|it| it == words);
    all.iter().any(is_there)
}

/// Right in front of the word, it says not to do it. "No" is missing, because "No, eliminar" does it.
const NOT: &str = "nicht, pas, niet, не, मत, न";

/// The same for the languages that write no spaces, and for what was done already: "已发送" (sent), "最近删除" (recently deleted).
const BEFORE: &str = "不 别 別 勿 已 未 最近";

/// What makes a thing of it, or says not to do it: "購入履歴" (what was bought), "送信済み" (sent), "削除しない" (don't delete).
const BEHIND: &str = "履歴 済 しない しません せず した され 中 先 元 者 一覧 方法 フォルダ アイテム ボックス トレイ 记录 記錄 紀錄 历史 歷史 \
                      내역 목록 기록 안함 하지 된 됨 함";

struct Entry {
    kind: Option<Kind>,
    /// It says to go on, and a thing beside it can say with what: "Valider la commande".
    goes_on: bool,
    english: Option<&'static str>,
    words: Vec<String>,
    is_whole: bool,
    /// As people count them, and the letters. Some words are read as two, because of the signs in them.
    size: (usize, usize),
}

/// What a button in another language does, as far as the lists know it.
pub(super) struct Found {
    /// Nothing if it goes on with whatever stands there, or is harmless.
    pub kind: Option<Kind>,
    /// What such a button is called in English, if its kind alone says too little.
    pub english: Option<&'static str>,
    /// Nothing for a thing and a verb with other words between them.
    entry: Option<&'static Entry>,
}

impl Found {
    fn by(entry: &'static Entry) -> Found {
        Found {
            kind: entry.kind,
            english: entry.english,
            entry: Some(entry),
        }
    }

    /// Whether it is a whole entry, and not one of those with a name in English or a thing and a verb.
    pub fn is_in_a_list(&self) -> bool {
        self.entry.is_some() && self.english.is_none()
    }

    /// Whether these words of a person say the same, and neither forbid it nor ask about it.
    pub fn is_ordered_by(&self, words: &str) -> bool {
        const FORBID: &str = "नहीं नको வேண்டாம் வேணாம் వద్దు না নয় ના નહીં ಬೇಡ വേണ്ട ਨਹੀਂ nein kein keine ne non no não nie nee hayır нет";
        let name = names::read(words);
        let said: Vec<_> = name.words.iter().map(|it| plain(it)).collect();
        let has = |list: &str| said.iter().any(|it| names::read(list).words.contains(it));
        let same = |it: Found| it.kind == self.kind && it.english == self.english;
        !words.contains('?')
            && !has(FORBID)
            && !has(NOT)
            && !has(QUESTIONS)
            && find(&name).is_some_and(same)
    }

    /// Whether the name says little else. A headline with such a word in it has more to say.
    pub fn is_most_of(&self, name: &str) -> bool {
        /// "बुकिंग की पुष्टि करें"
        const SHORT: usize = 4;
        let (words, letters) = size(name);
        match self.entry {
            None => words <= SHORT,
            Some(entry) if entry.words[0].contains(is_joined) => letters <= entry.size.1 + 4,
            Some(entry) => words <= entry.size.0 + 1,
        }
    }

    /// "Supprimer cette adresse", and not a question such as "Comment supprimer mon compte". A long one is a headline.
    pub fn is_an_order(&self, name: &str) -> bool {
        const LONGEST: usize = 5;
        static ASKS: OnceLock<Vec<String>> = OnceLock::new();
        let asks = ASKS.get_or_init(|| names::read(QUESTIONS).words);
        let words: Vec<_> = names::read(name).words.iter().map(|it| plain(it)).collect();
        let is_at_an_end = self
            .entry
            .is_none_or(|it| words.starts_with(&it.words) || words.ends_with(&it.words));
        size(name).0 <= LONGEST && is_at_an_end && !words.iter().any(|word| asks.contains(word))
    }
}

/// How, why, when, where, who, which.
const QUESTIONS: &str = "wie warum weshalb wann wo wer welche welches comment pourquoi quand qui quel quelle como cómo cuando cuándo \
                         donde dónde quien quién cual cuál quando onde quem qual come perché dove chi quale hoe waarom wanneer waar \
                         wie welke jak dlaczego kiedy gdzie kto nasıl neden kim hur varför när var vem bagaimana mengapa как почему \
                         когда где кто какой كيف لماذا متى أين من कैसे क्यों कब कहाँ कौन क्या எப்படி ஏன் எப்போது எங்கே யார் কীভাবে কেন કેવી \
                         કેમ ఎలా ఎందుకు ಹೇಗೆ ಏಕೆ എങ്ങനെ എന്തുകൊണ്ട्";

fn size(text: &str) -> (usize, usize) {
    let letters = text.chars().filter(|it| it.is_alphanumeric());
    (text.split_whitespace().count(), letters.count())
}

struct Known {
    /// By their first word, with the place in the list.
    entries: HashMap<String, Vec<(usize, Entry)>>,
    /// Those in letters that are written without spaces.
    joined: Vec<Entry>,
    not: Vec<String>,
}

/// What the lists know about the name of a button.
pub(super) fn find(name: &Name) -> Option<Found> {
    let known = known();
    if name.foreign {
        let text = name.words.concat();
        let is_in = |entry: &&Entry| match entry.is_whole {
            true => text == entry.words[0],
            false => is_done(&text, &entry.words[0]),
        };
        if text.contains(is_joined)
            && let Some(entry) = known.joined.iter().find(is_in)
        {
            return Some(Found::by(entry));
        }
    }
    let words = [&name.words, &name.pieces]
        .map(|words| words.iter().map(|it| plain(it)).collect::<Vec<_>>());
    let found = words.each_ref().map(|words| first_of(words));
    let found = found.into_iter().flatten().min_by_key(|(place, _)| *place);
    let found = found.map(|(_, entry)| entry);
    let in_pairs = || {
        let is_refused = |at: usize| at > 0 && known.not.contains(&words[0][at - 1]);
        pairs::find(&words[0], is_refused).map(|it| Found {
            kind: Some(it.kind),
            english: it.english,
            entry: None,
        })
    };
    match found.filter(|it| !it.goes_on) {
        Some(entry) => Some(Found::by(entry)),
        None => in_pairs().or_else(|| found.map(Found::by)),
    }
}

/// Every word of these lists, with what it does and what it is called in English.
#[cfg(test)]
pub(super) fn all_words() -> impl Iterator<Item = (Kind, Option<&'static str>, &'static str)> {
    let words = |list: &'static str| list.split(',').map(|it| it.trim().trim_start_matches('='));
    let all = WORDS
        .iter()
        .filter_map(|(kind, list)| Some(((*kind)?, None, *list)));
    let named = NAMED
        .iter()
        .map(|(kind, english, list)| (*kind, Some(*english), *list));
    all.chain(named)
        .flat_map(move |(kind, english, list)| words(list).map(move |it| (kind, english, it)))
}

/// Without the number at the end. Letters that only look the same stay different here: "beli" buys something, and "Bell" does not.
fn plain(word: &str) -> String {
    let name = word.trim_end_matches(|c: char| c.is_ascii_digit());
    if name.is_empty() { word } else { name }.into()
}

/// In small letters, with a capital and in capitals. Some small letters look like Latin ones, and the capital does not.
fn written(text: &str) -> [String; 3] {
    let text = text.trim();
    [text.into(), names::capital(text), text.to_uppercase()]
}

fn first_of(words: &[String]) -> Option<&'static (usize, Entry)> {
    let known = known();
    let fits = |at: usize, entry: &Entry| {
        let is_there = words[at..].starts_with(&entry.words);
        let is_refused = at > 0 && known.not.contains(&words[at - 1]);
        let is_all = words.len() == entry.words.len();
        is_there && !is_refused && (is_all || !entry.is_whole)
    };
    let all = words.iter().enumerate().flat_map(|(at, word)| {
        let entries = known.entries.get(word).into_iter().flatten();
        entries.filter(move |(_, entry)| fits(at, entry))
    });
    all.min_by_key(|(place, _)| *place)
}

fn is_done(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let (before, behind) = (&text[..at], &text[at + word.len()..]);
        let mut refused = BEFORE.split_whitespace();
        let mut things = BEHIND.split_whitespace();
        !refused.any(|it| before.ends_with(it)) && !things.any(|it| behind.starts_with(it))
    })
}

/// Thai, Japanese, Chinese and Korean, where the end of a word is not to be seen or belongs to the grammar.
fn is_joined(c: char) -> bool {
    matches!(c, '\u{e00}'..='\u{e7f}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}')
}

fn known() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    // Read like every name, because some signs inside a word get lost there.
    let words = |text: &str| names::read(text).words;
    let keys = move |text: &str| {
        words(text)
            .iter()
            .map(|word| plain(word))
            .collect::<Vec<_>>()
    };
    KNOWN.get_or_init(|| {
        let mut entries: HashMap<_, Vec<_>> = HashMap::new();
        let mut joined = Vec::new();
        let named = NAMED
            .iter()
            .map(|(kind, english, list)| (Some(*kind), Some(*english), *list));
        let all = WORDS.iter().map(|(kind, list)| (*kind, None, *list));
        let last = WORDS.len() + NAMED.len();
        let all = all.chain(named).chain([(None, None, GOES_ON)]).enumerate();
        let all = all.flat_map(|(group, (kind, english, list))| {
            list.split(',')
                .map(move |it| (group == last, kind, english, it))
        });
        for (place, (goes_on, kind, english, text)) in all.enumerate() {
            let is_whole = text.trim().starts_with('=');
            let entry = |words| Entry {
                kind,
                goes_on,
                english,
                words,
                is_whole,
                size: size(text.trim().trim_start_matches('=')),
            };
            if text.contains(is_joined) {
                joined.push(entry(vec![words(text).concat()]));
                continue;
            }
            let mut different: Vec<_> = written(text).iter().map(|text| keys(text)).collect();
            different.dedup();
            for words in different {
                let first = words[0].clone();
                entries
                    .entry(first)
                    .or_default()
                    .push((place, entry(words)));
            }
        }
        Known {
            entries,
            joined,
            not: NOT.split(',').flat_map(keys).collect(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A comma too many, or a sign that nobody can read, would match every button.
    #[test]
    fn every_entry_says_something() {
        let known = known();
        let all = known.entries.values().flatten().map(|(_, entry)| entry);
        for entry in all.chain(&known.joined) {
            let letters: usize = entry.words.iter().map(|word| word.chars().count()).sum();
            assert!(letters >= 2, "{:?}", entry.words);
        }
    }
}
