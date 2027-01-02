//! What people say about the two modes in Indian languages and mixed with English: "safe mode चालू करो", "mujhse mat pucho",
//! "யோலோ மோட் ஆன் பண்ணு", "पाठवण्याआधी मला विचारा".
//!
//! Each word gets one plain word from a table, and the patterns say which rows of those count. One word that is not in the
//! table, and nothing is changed: "Sam से मत पूछो" is about Sam.

use super::{CLOSED, DO, DOING, LEADS, POLITE, STOP, without_endings, without_marks};
use crate::Mode;
use crate::itself::AboutMode;
use crate::itself::mode::fits;
use std::collections::HashMap;
use std::sync::LazyLock;

/// As in `itself/mode.rs`: `#` is the name of a mode, `a|b` is one of the two, and `[a|b]` can also be missing. "Often" is
/// "again" and "every time", and "any" is "anything". A "deed" is what safe mode asks about, such as "send". "Na" is a "not" that
/// only counts in front of a verb. Behind it, it is a "please": "मुझसे पूछो ना".
const TURNS_ON: &[&str] = &["#", "[me|you] # [on] do|go|use|want [do]", "# on"];
const TURNS_OFF: &[&str] = &["[me|you] # off|not-want [do]"];
const STOPS_ASKING: &[&str] = &[
    "[often|any] me [often|any] dont-ask",
    "often dont-ask",
    "[often|any] me [often|any] not|na ask [do]",
    "often not|na ask [do]",
    "not|na ask me [often|any]",
    "[often|any] me [often|any] ask [do] not|not-want",
    "[me] [often|any] ask off|stop [do]",
];
const ASKS_FIRST: &[&str] = &[
    "[often|any] deed before [often|any] [me] [often|any] ask [do]",
    "me [often|any] deed before ask [do]",
    "[me] ask [do] [often|any] deed before",
    "[me] without-asking [often|any] not|na deed [do]",
    "[me] without-asking [often|any] deed [do] not|not-want",
    "[me] without-asking [often|any] dont-deed",
    "always me ask [do]",
    "me always ask [do]",
];
/// "मुझसे मत पूछो" alone, which is also "who knows?". With "from now on" it is clear.
const PERHAPS_STOPS: &[&str] = &[
    "me dont-ask",
    "me not|na ask [do]",
    "not|na ask me",
    "me ask [do] not|not-want",
];
/// "Safe mode क्या है" is not among them: whoever asks that wants to know what it is.
const ASKS_WHICH: &[&str] = &[
    "[you] which mode [you] [on] is [whether]",
    "[you] which mode [you] on",
    "[whether] [you] # on|off is [whether]",
    "# on|off whether",
];

/// What the words say, with a `|` between the forms. First in their own letters, then in Latin ones. What says nothing here has an
/// empty place at the front.
const WORDS: &[(&str, &str)] = &[
    (
        "yolo",
        "yolo|yo lo|योलो|यो लो|யோலோ|யோ லோ|యోలో|యో లో|ಯೋಲೋ|ಯೊಲೊ|യോലോ|ইয়োলো|ইওলো|યોલો|ਯੋਲੋ|ୟୋଲୋ|یولو",
    ),
    (
        "safe",
        "safe|सेफ|सेफ्टी|सुरक्षित|சேஃப்|சேப்|சேஃப்டி|பாதுகாப்பான|பாதுகாப்பு|సేఫ్|సురక్షిత|ಸೇಫ್|ಸುರಕ್ಷಿತ|സേഫ്|സുരക്ഷിത|সেফ|\
         নিরাপদ|સેફ|સુરક્ષિત|ਸੇਫ|ਸੁਰੱਖਿਅਤ|ସେଫ୍|سیف|محفوظ",
    ),
    (
        "mode",
        "mode|मोड|மோட்|மோடு|மோடை|மோட்ல|மோடில்|மோட்டில்|மோடுக்கு|மோட்டுக்கு|மோட்க்கு|முறை|మోడ్|మోడ్‌లో|మోడ్లో|మోడ్‌కి|మోడ్కి|\
         ಮೋಡ್|ಮೋಡ್‌ಗೆ|ಮೋಡ್ಗೆ|ಮೋಡ್‌ನಲ್ಲಿ|ಮೋಡ್ನಲ್ಲಿ|മോഡ്|മോഡിലേക്ക്|മോഡിൽ|মোড|মোডে|મોડ|મોડમાં|ਮੋਡ|ମୋଡ୍|ମୋଡ|موڈ",
    ),
    ("mode is", "മോഡിലാണ്|മോഡാണ്"),
    (
        "on",
        "on|ऑन|ओन|चालू|शुरू|सुरू|ஆன்|ஆன்ல|ஆனில்|ఆన్|ఆన్‌లో|ఆన్లో|ಆನ್|ಓನ್|ഓൺ|അൺ|অন|চালু|ચાલુ|ઓન|ਚਾਲੂ|ਆਨ|ଅନ୍|ଚାଲୁ|آن|چالو|chalu|\
         chaalu|chaloo|shuru",
    ),
    (
        "off",
        "off|ऑफ|ओफ|हटाओ|हटा|निकालो|ஆஃப்|ஆப்|ஆஃப்ல|ఆఫ్|ಆಫ್|ഓഫ്|অফ|ઓફ|ਆਫ|ଅଫ୍|آف|ہٹاؤ|hatao",
    ),
    (
        "go",
        "switch|change|set|स्विच|सेट|बदलो|बदल|बदलें|लगाओ|लगा|लगाना|जाओ|चलो|மாத்து|மாத்துங்க|மாற்று|மாற்றுங்கள்|மாறு|மாறுங்க|போ|\
         போங்க|போடு|போடுங்க|మార్చు|మార్చండి|మారు|వెళ్ళు|వెళ్లు|పెట్టు|పెట్టండి|ಬದಲಿಸು|ಬದಲಿಸಿ|ಬದಲಾಯಿಸು|ಬದಲಾಯಿಸಿ|ಹೋಗು|ಹೋಗಿ|ಹಾಕು|\
         ಹಾಕಿ|മാറ്റൂ|മാറ്റുക|മാറുക|മാറൂ|പോകൂ|ഇടൂ|বদলাও|বদলান|যাও|যান|দাও|লাগাও|लावा|लाव|બદલો|જાઓ|લગાવો|ਬਦਲੋ|ਜਾਓ|ਲਗਾਓ|ਲਾਓ|ଯାଅ|\
         بدلو|جاؤ|لگاؤ|badlo|badal|lagao|laga|jao|chalo|maathu|mathu|maathunga|maatru|po|podu|podunga|marchu|pettu|hogu|haaku|\
         badalisu|maattu|maattuka",
    ),
    (
        "use",
        "use|यूज|इस्तेमाल|उपयोग|वापरा|யூஸ்|பயன்படுத்து|பயன்படுத்துங்கள்|యూజ్|వాడు|వాడండి|ಯೂಸ್|ಬಳಸು|ಬಳಸಿ|ഉപയോഗിക്കൂ|ഉപയോഗിക്കുക|\
         ইউজ|ব্যবহার|વાપરો|ਵਰਤੋ|استعمال|istemal|istemaal|upyog",
    ),
    (
        "want",
        "चाहिए|चाहिये|पाहिजे|हवा|வேணும்|வேண்டும்|కావాలి|ಬೇಕು|വേണം|চাই|જોઈએ|ਚਾਹੀਦਾ|چاہیے|chahiye|chahie|venum|kavali|beku",
    ),
    (
        "not-want",
        "नहीं चाहिए|नही चाहिए|नको|வேண்டாம்|வேணாம்|వద్దు|ಬೇಡ|വേണ്ട|চাই না|নয়|નથી જોઈતું|ਨਹੀਂ ਚਾਹੀਦਾ|نہیں چاہیے|nahi chahiye|\
         nahin chahiye|vendam|venam|vendaam|venaam|vaddu|beda|venda",
    ),
    (
        "me",
        "मुझसे|मुझ से|मुझको|मुझे|मेरे से|मेरेसे|हमसे|मला|माझ्याकडे|என்கிட்ட|என்கிட்டே|என் கிட்ட|என்னிடம்|என்னை|என்ன கிட்ட|\
         నన్ను|నన్నూ|నాకు|ನನ್ನನ್ನು|ನನ್ನ|ನನ್ನನ್ನ|ನನಗೆ|എന്നോട്|എന്നെ|আমাকে|আমায়|મને|ਮੈਨੂੰ|ਮੇਰੇ ਤੋਂ|ମୋତେ|مجھ سے|مجھے|مجھ کو|\
         mujhse|mujh se|mujhe|mujhko|mere se|mala|enkitta|en kitta|ennidam|ennai|nannu|nanna|nannannu|ennodu|ennod|amake|mane|\
         mainu|mainoo",
    ),
    (
        "ask",
        "पूछो|पूछ|पूछें|पूछिए|पूछिये|पूछना|पूछा करो|पूछ लो|पूछ लेना|विचारा|विचार|विचारू|विचारणं|கேளு|கேளுங்க|கேளுங்கள்|கேள்|\
         கேக்க|கேட்க|கேக்கணும்|கேக்கறத|கேக்குறத|கேட்பதை|கேக்கறது|అడుగు|అడగండి|అడగాలి|అడగడం|అడగటం|ಕೇಳು|ಕೇಳಿ|ಕೇಳೋದು|ಕೇಳೋದನ್ನು|\
         ಕೇಳುವುದನ್ನು|ചോദിക്കൂ|ചോദിക്കുക|ചോദിക്ക്|ചോദിക്കണം|ചോദിക്കുന്നത്|জিজ্ঞাসা|জিজ্ঞেস|জিগ্যেস|પૂછો|પૂછ|પૂછજો|પૂછશો|\
         પૂછવાનું|ਪੁੱਛੋ|ਪੁੱਛ|ਪੁੱਛਣਾ|ପଚାର|ପଚାରନ୍ତୁ|پوچھو|پوچھ|پوچھیں|پوچھنا|pucho|poocho|puchho|poochho|puch|pooch|puchna|\
         poochna|puchhna|kelu|kelunga|kel|kekka|ketka|kekkaratha|adugu|adagandi|keli|chodikku|chodikkuka|jiggesh|jiggasha|\
         vichara|vichar|vicharu",
    ),
    (
        "dont-ask",
        "கேக்காத|கேக்காதே|கேக்காதீங்க|கேட்காத|கேட்காதே|கேட்காதீங்க|கேட்காதீர்கள்|கேக்க வேண்டாம்|கேக்க வேணாம்|கேட்க வேண்டாம்|\
         అడగకు|అడగకండి|అడగొద్దు|అడగవద్దు|ಕೇಳಬೇಡ|ಕೇಳಬೇಡಿ|ചോദിക്കരുത്|ചോദിക്കണ്ട|ചോദിക്കല്ലേ|ചോദിക്കേണ്ട|kekkatha|kekkadha|\
         kekkathe|kekkadhe|kekkathinga|kekkadhinga|ketkathe|ketkadhe|kekka vendam|kekka venam|adagaku|adagakandi|adagoddu|\
         kelabeda|kelabedi|chodikkaruthu|chodikkanda",
    ),
    (
        "without-asking",
        "पूछे बिना|बिना पूछे|पूछे बगैर|न पूछकर|विचारल्याशिवाय|கேக்காம|கேக்காமல்|கேட்காமல்|கேட்காம|అడగకుండా|ಕೇಳದೆ|ചോദിക്കാതെ|\
         না জিজ্ঞাসা করে|પૂછ્યા વિના|ਪੁੱਛੇ ਬਿਨਾਂ|ਬਿਨਾਂ ਪੁੱਛੇ|پوچھے بغیر|بغیر پوچھے|puche bina|pooche bina|bina puche|\
         bina pooche|kekkama|kekkamal|ketkamal|adagakunda|kelade|chodikkathe",
    ),
    (
        "not",
        "मत|नहीं|नही|नका|না|নহয়|નહીં|નહિ|ਨਹੀਂ|ନାହିଁ|مت|نہیں|mat|nahi|nahin|nako|naka",
    ),
    ("na", "न|ना|ન|ના|ਨਾ|نہ|na"),
    (
        "often",
        "बार बार|फिर से|फिर|दोबारा|दुबारा|हर बार|परत|पुन्हा|மறுபடியும்|திரும்ப|சும்மா சும்மா|ஒவ்வொரு தடவையும்|మళ్ళీ|మళ్లీ|ఇంక|\
         ప్రతిసారీ|ಮತ್ತೆ|ಪ್ರತಿ ಸಲ|വീണ്ടും|আর|আবার|বারবার|বার বার|ફરી|ફરીથી|વારંવાર|ਫਿਰ|ਵਾਰ ਵਾਰ|پھر|بار بار|baar baar|bar bar|\
         phir se|phir|dobara|har baar|marupadiyum|thirumba|malli",
    ),
    (
        "any",
        "कुछ भी|कुछ|कोई सवाल|सवाल|काही|काहीही|எதுவும்|எதையும்|ஒண்ணும்|எதையுமே|எதுவுமே|ఏమీ|ఏదీ|ఏదైనా|ಏನೂ|ಏನನ್ನೂ|ಏನಾದರೂ|ഒന്നും|\
         എന്തെങ്കിലും|কিছু|કંઈ|કંઈ પણ|ਕੁਝ|ਕੁਝ ਵੀ|کچھ|کچھ بھی|kuch bhi|kuch|kuchh|koi sawal|edhuvum|ethuvum|edhaiyum|onnum|emi",
    ),
    (
        "always",
        "हमेशा|सदा|नेहमी|எப்பவும்|எப்போதும்|எப்பவுமே|ఎప్పుడూ|ఎల్లప్పుడూ|ಯಾವಾಗಲೂ|എപ്പോഴും|সবসময়|সব সময়|હંમેશા|ਹਮੇਸ਼ਾ|ہمیشہ|\
         hamesha|eppavum|eppovum|eppothum|eppudu",
    ),
    (
        "before",
        "से पहले|से पहिले|पहले|के पहले|आधी|पूर्वी|முன்னாடி|முன்னால|முன்|முன்பு|ముందు|ముందే|ಮೊದಲು|ಮುಂಚೆ|ಮುನ್ನ|മുമ്പ്|മുൻപ്|\
         മുന്നേ|আগে|પહેલા|પહેલાં|ਤੋਂ ਪਹਿਲਾਂ|ਪਹਿਲਾਂ|ପୂର୍ବରୁ|سے پہلے|پہلے|se pehle|se pahle|pehle|pahle|munnadi|munnaadi|munnala|\
         mun|mundu|modalu|munche|mumbu|mumb|aage|age|pehla|pehlan|adhi",
    ),
    (
        "deed before",
        "पाठवण्याआधी|पाठवण्यापूर्वी|पाठवायच्या आधी|हटवण्याआधी|खरेदी करण्याआधी",
    ),
    (
        "deed",
        "भेजने|भेजना|भेजो|भेज|डिलीट|मिटाने|हटाने|खरीदने|भुगतान|पेमेंट|पैसे देने|शेयर|पोस्ट|पाठवण्याच्या|पाठवू|அனுப்பும்|\
         அனுப்பற|அனுப்புற|அனுப்பறதுக்கு|அனுப்புறதுக்கு|அனுப்புவதற்கு|அனுப்பு|டெலிட்|டிலீட்|அழிக்கும்|அழிக்கறதுக்கு|அழிப்பதற்கு|\
         வாங்கும்|வாங்கறதுக்கு|வாங்குவதற்கு|பணம் கட்டறதுக்கு|పంపే|పంపడానికి|పంపించే|పంపు|డిలీట్|తొలగించే|కొనే|కొనడానికి|\
         ಕಳುಹಿಸುವ|ಕಳಿಸುವ|ಕಳಿಸೋ|ಕಳಿಸು|ಡಿಲೀಟ್|ಅಳಿಸುವ|ಖರೀದಿಸುವ|ಕೊಳ್ಳುವ|അയക്കുന്നതിന്|അയക്കുന്നതിനു|അയയ്ക്കുന്നതിന്|\
         അയയ്ക്കുന്നതിനു|അയക്കും|ഡിലീറ്റ്|മായ്ക്കുന്നതിന്|വാങ്ങുന്നതിന്|পাঠানোর|পাঠাবার|পাঠিও|ডিলিট|মোছার|কেনার|મોકલતા|મોકલતાં|\
         મોકલવા|મોકલો|ડિલીટ|ખરીદતા|ਭੇਜਣ|ਭੇਜੋ|ਡਿਲੀਟ|ਮਿਟਾਉਣ|ਖਰੀਦਣ|ପଠାଇବା|بھیجنے|بھیجو|ڈیلیٹ|مٹانے|خریدنے|send|delete|pay|buy|\
         share|post|order|payment|bhejne|bhejna|bhejo|bhej|mitane|hatane|kharidne|kharidna|anupparathuku|anuprathuku|\
         anupparadhuku|anuppurathuku|anuppum|anuppu|vangarathuku|pampe|pampadaniki|kone|kaluhisuva|kaliso|ayakkunnathinu|\
         pathanor|mokalta|bhejan",
    ),
    (
        "dont-deed",
        "அனுப்பாத|அனுப்பாதே|அனுப்பாதீங்க|அழிக்காத|வாங்காத|పంపకు|పంపకండి|ಕಳಿಸಬೇಡ|ಕಳುಹಿಸಬೇಡಿ|അയക്കരുത്|anuppatha|anuppadha|\
         pampaku",
    ),
    (
        "which",
        "कौन सा|कौन सी|कौनसा|कौनसी|कौन से|किस|कोणता|कोणत्या|எந்த|எது|ఏ|ఏది|ಯಾವ|ഏത്|ഏതു|কোন|કયો|કયા|ਕਿਹੜਾ|ਕਿਹੜੇ|ਕਿਸ|କେଉଁ|کون سا|\
         کس|kaun sa|kaunsa|kaun si|kaunse|kaun se|konsa|kon sa|kis|entha|endha|yava|ethu|kon|kayo|kehra",
    ),
    (
        "you",
        "तुम|आप|तू|நீ|நீங்க|நீங்கள்|నువ్వు|మీరు|ನೀನು|ನೀವು|നീ|നിങ്ങൾ|তুমি|আপনি|તમે|ਤੁਸੀਂ|تم|آپ|tum|aap|nee|neenga|nuvvu|meeru|\
         neenu|neevu",
    ),
    (
        "is",
        "है|हो|हैं|आहे|आहेस|இருக்கு|இருக்கிறது|இருக்க|இருக்கீங்க|இருக்கிறாய்|ఉంది|ఉన్నావు|ఉన్నారు|ಇದೆ|ಇದ್ದೀಯ|ಇದ್ದೀರ|ಇದ್ದೀರಿ|\
         ആണ്|ഉണ്ട്|আছে|আছো|আছেন|છે|છો|ਹੈ|ਹੋ|ଅଛି|ہے|ہو|hai|ho|hain|irukku|iruku|iruke|irukinga|undi|unnavu|ide|aanu|ache|che",
    ),
    ("is whether", "இருக்கா|irukka|iruka|irukkaa"),
    ("whether", "क्या|का|ਕੀ|کیا|kya"),
    (
        "from-now-on",
        "अब|अब से|आगे से|आज से|இனி|இனிமே|இனிமேல்|இப்ப இருந்து|ఇక|ఇకనుండి|ఇకపై|ಇನ್ನು|ಇನ್ಮುಂದೆ|ഇനി|ഇനിമുതൽ|এখন থেকে|હવે|હવેથી|ਹੁਣ|\
         ਹੁਣ ਤੋਂ|اب|اب سے|ab|ab se|aage se|aaj se|ini|inime|inimel|inimae",
    ),
    ("do", "किया करो|pannidu|பண்ணிடு"),
    // Endings that stand alone, "please", "or", and "doing" before "before".
    (
        "",
        "में|मे|पर|पे|को|के|से|या|और|करने|करण्याच्या|ला|டா|கு|க்கு|ல|ல்|இல்|ஐ|பண்றதுக்கு|பண்ணறதுக்கு|பண்ணும்|செய்யும்|செய்வதற்கு|அல்லது|லோ|లో|కి|కు|ను|లేదా|చేసే|ಗೆ|\
         ನಲ್ಲಿ|ಅಲ್ಲಿ|ಅಥವಾ|ಮಾಡುವ|ൽ|അല്ലെങ്കിൽ|ചെയ്യുന്നതിന്|ചെയ്യുന്നതിനു|বা|করার|এ|તે|માં|\
         પર|કે|કરતા|કરતાં|ਵਿੱਚ|ਨੂੰ|ਤੋਂ|ਜਾਂ|ਕਰਨ|ରେ|میں|پر|کو|سے|یا|کرنے|mein|me|main|par|pe|ko|ke|se|\
         ya|aur|karne|da|ku|la|le|il|pandrathuku|panrathuku|lo|ki|ge|nalli|ma|te|please|\
         plz|now|प्लीज|ப்ளீஸ்|ప్లీజ్|ಪ್ಲೀಸ್|പ്ലീസ്|প্লিজ|પ્લીઝ|ਪਲੀਜ਼|پلیز",
    ),
];

/// "से पहले" and "किया करो" are two words, and no form has more than three.
const MOST_IN_A_FORM: usize = 3;

static FORMS: LazyLock<HashMap<String, &'static str>> = LazyLock::new(|| {
    let mut forms = HashMap::new();
    let plain = |form: &str| form.split(' ').map(normal).collect::<Vec<_>>().join(" ");
    for (said, all) in WORDS {
        for form in all.split('|') {
            forms.entry(plain(form)).or_insert(*said);
        }
    }
    let lists = [("off", CLOSED), ("do", DO), ("do", DOING), ("stop", STOP)];
    for (said, all) in lists.into_iter().chain([("", LEADS), ("", POLITE)]) {
        for form in all {
            forms.entry(plain(form)).or_insert(said);
        }
    }
    forms
});

/// What they said, and whether nothing else can be meant.
pub(crate) fn read(text: &str) -> Option<(AboutMode, bool)> {
    let (words, named, lasts) = plainly(text)?;
    let fits_any = |patterns: &[&str]| patterns.iter().any(|it| fits(it, &words));
    let set = |mode| Some((AboutMode::Set(mode), words != ["#"]));
    match named {
        Some(mode) if fits_any(TURNS_ON) => set(mode),
        Some(mode) if fits_any(TURNS_OFF) => set(mode.other()),
        _ if fits_any(ASKS_WHICH) => Some((AboutMode::Which, true)),
        None if fits_any(PERHAPS_STOPS) && !lasts => Some((AboutMode::Unclear, false)),
        None if fits_any(STOPS_ASKING) => set(Mode::Yolo),
        None if fits_any(ASKS_FIRST) => set(Mode::Safe),
        _ => None,
    }
}

/// Whether the text has the word "mode" or the name of one.
pub(crate) fn is_named(text: &str) -> bool {
    let plain = text.split_whitespace().map(|word| {
        let word = word.trim_matches(|c: char| c.is_ascii_punctuation() || c == '।');
        FORMS.get(&normal(word)).copied().unwrap_or_default()
    });
    plain
        .flat_map(str::split_whitespace)
        .any(|it| matches!(it, "mode" | "yolo" | "safe"))
}

/// One plain word for each, with a `#` for the name of a mode, which one that is, and whether it is said to be so from now on.
/// Nothing if a word is not known.
fn plainly(text: &str) -> Option<(Vec<&'static str>, Option<Mode>, bool)> {
    let text = without_endings(&text.replace('-', " "));
    let all: Vec<String> = text.split_whitespace().map(normal).collect();
    let all: Vec<&str> = all
        .iter()
        .map(String::as_str)
        .filter(|word| !word.is_empty())
        .collect();
    let mut said: Vec<&'static str> = Vec::new();
    let mut rest = &all[..];
    while !rest.is_empty() {
        let longest = (1..=MOST_IN_A_FORM.min(rest.len())).rev();
        let (length, words) = longest
            .filter_map(|length| Some((length, FORMS.get(&rest[..length].join(" "))?)))
            .next()?;
        for word in words.split_whitespace() {
            // "कर दो" is one "do", and "send or delete" is one deed.
            if said.last() != Some(&word) {
                said.push(word);
            }
        }
        rest = &rest[length..];
    }
    let all = said.len();
    said.retain(|it| *it != "from-now-on");
    let lasts = said.len() < all;
    if said.last() == Some(&"na") {
        said.pop();
    }
    let (words, mode) = named(&said)?;
    Some((words, mode, lasts))
}

/// "YOLO mode", "mode YOLO", and "YOLO" alone if there is a verb with it. "Safe" alone is no name.
fn named(said: &[&'static str]) -> Option<(Vec<&'static str>, Option<Mode>)> {
    let mode = |word: &str| match word {
        "yolo" => Some(Mode::Yolo),
        "safe" => Some(Mode::Safe),
        _ => None,
    };
    let Some(place) = said.iter().position(|word| mode(word).is_some()) else {
        return Some((said.to_vec(), None));
    };
    let name = said[place];
    let (from, to) = match (place.checked_sub(1).map(|it| said[it]), said.get(place + 1)) {
        (_, Some(&"mode")) => (place, place + 2),
        (Some("mode"), _) => (place - 1, place + 1),
        _ if name == "yolo" && said.len() > 1 => (place, place + 1),
        _ => return None,
    };
    let words = [&said[..from], &["#"], &said[to..]].concat();
    Some((words, mode(name)))
}

/// Many write a word in two ways, and a letter can be stored in two ways. The dot below a letter, signs that nobody sees and the two
/// forms of a letter at the end of a word are the same here.
fn normal(word: &str) -> String {
    let mut plain = String::with_capacity(word.len());
    for c in without_marks(word).to_lowercase().chars() {
        plain.push_str(match c {
            // The dot below in five scripts, and what joins letters or keeps them apart.
            '\u{93c}' | '\u{9bc}' | '\u{a3c}' | '\u{abc}' | '\u{cbc}' | '\u{200b}'..='\u{200d}' => {
                ""
            }
            // Letters that are stored together with their dot.
            '\u{95b}' => "ज",
            '\u{95e}' => "फ",
            '\u{9df}' => "য",
            '\u{a5b}' => "ਜ",
            '\u{a5e}' => "ਫ",
            '\u{a36}' => "ਸ",
            '\u{901}' => "\u{902}",
            // Malayalam letters at the end of a word.
            '\u{d7a}' => "ണ്",
            '\u{d7b}' => "ന്",
            '\u{d7c}' => "ര്",
            '\u{d7d}' => "ല്",
            '\u{d7e}' => "ള്",
            c => {
                plain.push(c);
                continue;
            }
        });
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Of two meanings only the first would count, and nobody would notice.
    #[test]
    fn no_form_stands_in_two_rows() {
        for (said, all) in WORDS {
            for form in all.split('|') {
                let plain: Vec<_> = form.split(' ').map(normal).collect();
                assert_eq!(FORMS.get(&plain.join(" ")), Some(said), "{form}");
            }
        }
    }

    /// Two scripts in one word are a slip of whoever wrote the table, and nobody says it so.
    #[test]
    fn a_form_is_in_one_script() {
        for form in WORDS.iter().flat_map(|(_, all)| all.split('|')) {
            let mut scripts = form
                .chars()
                .filter(|c| !" -\u{200c}\u{200d}".contains(*c))
                .map(|c| match c {
                    '\u{600}'..='\u{6ff}' => 0x600,
                    c => u32::from(c) / 0x80,
                });
            let first = scripts.next();
            assert!(scripts.all(|it| Some(it) == first), "{form}");
        }
    }
}
