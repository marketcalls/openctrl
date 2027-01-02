//! A presentation with every layout, in several languages. The tests read it, and the example `samples` writes it into files for
//! people to look at. All of it is made up.

use openctrl_core::slides::{Column, Look, Number, Picture, Presentation, Slide};
use openctrl_picture::{Pixmap, file};

/// The name of the picture that the slides use.
pub const RIVER: &str = "river";

/// A head, and the points below it.
type Below = (&'static str, &'static [&'static str]);

/// What stands on the slides, in one language.
pub struct Texts {
    /// For the name of a file.
    pub language: &'static str,
    pub name: &'static str,
    pub first: [&'static str; 2],
    /// A title, and points.
    pub points: Below,
    /// More points than one slide has room for.
    pub long: Below,
    /// A title, a line below it, and the columns with their heads.
    pub columns: [(&'static str, &'static str, &'static [Below]); 2],
    pub number: [&'static str; 3],
    pub table: (&'static str, &'static [&'static [&'static str]]),
    pub picture: Below,
    pub title: [&'static str; 2],
    pub last: [&'static str; 2],
    pub notes: &'static str,
}

pub const ALL: [Texts; 4] = [ENGLISH, HINDI, TAMIL, ARABIC];

impl Texts {
    pub fn presentation(&self, look: Look) -> Presentation {
        let all = |texts: &[&str]| -> Vec<String> { texts.iter().map(|it| (*it).into()).collect() };
        let title = |[title, under]: [&str; 2]| Slide {
            title: title.into(),
            under: under.into(),
            ..Slide::default()
        };
        let points = |(title, points): (&str, &[&str])| Slide {
            title: title.into(),
            points: all(points),
            ..Slide::default()
        };
        let [two, three] = self.columns.map(|(title, under, columns)| Slide {
            title: title.into(),
            under: under.into(),
            columns: columns
                .iter()
                .map(|(head, points)| Column {
                    title: (*head).into(),
                    points: all(points),
                })
                .collect(),
            ..Slide::default()
        });
        let [heading, value, about] = self.number;
        Presentation {
            name: self.name.into(),
            look,
            slides: vec![
                title(self.first),
                Slide {
                    notes: self.notes.into(),
                    ..points(self.points)
                },
                two,
                three,
                Slide {
                    title: heading.into(),
                    number: Some(Number {
                        value: value.into(),
                        about: about.into(),
                    }),
                    ..Slide::default()
                },
                Slide {
                    title: self.table.0.into(),
                    table: self.table.1.iter().map(|row| all(row)).collect(),
                    ..Slide::default()
                },
                Slide {
                    picture: Some(Picture::Kept(RIVER.into())),
                    ..points(self.picture)
                },
                points(self.long),
                title(self.title),
                title(self.last),
            ],
            ..Presentation::default()
        }
    }
}

/// A river between green banks, so that one sees at once whether it is stretched.
pub fn river() -> Option<Vec<u8>> {
    let (width, height) = (800u32, 600u32);
    let mut picture = Pixmap::new(width, height)?;
    for (at, pixel) in picture
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let (x, y) = ((at as u32 % width) as f32, (at as u32 / width) as f32);
        let bend = 400.0 + 90.0 * (y / 95.0).sin();
        let is_sun = (x - 560.0).hypot(y - 120.0) < 60.0;
        let color = if is_sun {
            [250, 205, 90]
        } else if y < 240.0 {
            [205, 226, 238]
        } else if (x - bend).abs() < 40.0 + (y - 240.0) * 0.4 {
            [70, 130, 180]
        } else {
            [110, 155, 95]
        };
        pixel[..3].copy_from_slice(&color);
        pixel[3] = 255;
    }
    file::png(&picture, 1.0)
}

pub const ENGLISH: Texts = Texts {
    language: "english",
    name: "Water pollution",
    first: [
        "Clean water for every village",
        "Where the dirt comes from, and what each of us can do about it",
    ],
    points: (
        "Where the dirt comes from",
        &[
            "Waste water from houses reaches the river untreated",
            "Rain washes fertilizer out of the fields and into the wells",
            "Plastic falls apart into pieces that nobody can see",
        ],
    ),
    long: (
        "What everybody can do from tomorrow on",
        &[
            "Bring old medicine and paint to the collection point, and never pour them into the sink or onto the ground",
            "Use half of the washing powder that stands on the packet, because the water here is soft",
            "Keep animals away from the wells, with a fence that is at least ten steps from the water",
            "Give fertilizer only when no rain is expected for three days, and write down how much it was",
            "Tell the office at once when a pipe leaks, also at night and on a holiday",
            "Take part when the bank of the river is cleaned, on the first Saturday of every month",
        ],
    ),
    columns: [
        (
            "Today and in five years",
            "What the council has decided",
            &[
                (
                    "Today",
                    &[
                        "Four of ten wells are tested",
                        "Waste water flows into the river",
                        "Nobody writes down the results",
                    ],
                ),
                (
                    "In five years",
                    &[
                        "Every well is tested twice a year",
                        "A plant cleans the waste water",
                    ],
                ),
            ],
        ),
        (
            "Who does what",
            "",
            &[
                ("The council", &["Pays for the tests", "Builds the plant"]),
                (
                    "The school",
                    &["Measures the river every week", "Shows the results"],
                ),
                ("Every house", &["Sorts its rubbish", "Saves water"]),
            ],
        ),
    ],
    number: [
        "The wells last summer",
        "40%",
        "of the wells had more nitrate in them than is healthy for small children",
    ],
    table: (
        "What was found in the water",
        &[
            &["Place", "What was found", "What helps"],
            &[
                "Upper well",
                "Nitrate from the fields",
                "Less fertilizer, and a strip of grass",
            ],
            &["River", "Plastic and oil", "A net at the bridge"],
            &["School", "Nothing", "Go on testing"],
        ],
    ),
    picture: (
        "The river above the village",
        &[
            "Here the water is still clear, and fish live in it",
            "Two kilometres further down there are none",
        ],
    ),
    title: [
        "Questions and ideas",
        "We collect everything that comes up, and answer it next time",
    ],
    last: ["Thank you", "The next meeting is in spring"],
    notes: "Begin with the photo of the well.\nAsk who has tested their water, and wait for the answer.",
};

pub const HINDI: Texts = Texts {
    language: "hindi",
    name: "जल प्रदूषण",
    first: [
        "हर गाँव के लिए साफ़ पानी",
        "गंदगी कहाँ से आती है, और हम में से हर एक क्या कर सकता है",
    ],
    points: (
        "गंदगी कहाँ से आती है",
        &[
            "घरों का गंदा पानी बिना साफ़ किए नदी में पहुँचता है",
            "बारिश खेतों की खाद को बहाकर कुओं में ले जाती है",
            "प्लास्टिक इतने छोटे टुकड़ों में टूटता है कि दिखाई नहीं देता",
        ],
    ),
    long: (
        "कल से हर कोई क्या कर सकता है",
        &[
            "पुरानी दवाइयाँ और रंग जमा करने की जगह पर दें, उन्हें नाली में या ज़मीन पर कभी न डालें",
            "कपड़े धोने का पाउडर आधा ही डालें, क्योंकि यहाँ का पानी मीठा है",
            "जानवरों को कुओं से दूर रखें और कम से कम दस कदम दूर बाड़ लगाएँ",
            "खाद तभी डालें जब तीन दिन तक बारिश की संभावना न हो, और मात्रा लिख लें",
            "पाइप से पानी टपके तो तुरंत दफ़्तर को बताएँ, रात में और छुट्टी के दिन भी",
            "हर महीने के पहले शनिवार को नदी के किनारे की सफ़ाई में हिस्सा लें",
        ],
    ),
    columns: [
        (
            "आज और पाँच साल बाद",
            "पंचायत ने क्या तय किया है",
            &[
                (
                    "आज",
                    &[
                        "दस में से चार कुओं की जाँच होती है",
                        "गंदा पानी नदी में बहता है",
                        "नतीजे कोई नहीं लिखता",
                    ],
                ),
                (
                    "पाँच साल बाद",
                    &[
                        "हर कुएँ की साल में दो बार जाँच होगी",
                        "एक संयंत्र गंदा पानी साफ़ करेगा",
                    ],
                ),
            ],
        ),
        (
            "कौन क्या करेगा",
            "",
            &[
                ("पंचायत", &["जाँच का खर्च देगी", "संयंत्र बनवाएगी"]),
                ("स्कूल", &["हर हफ़्ते नदी की जाँच", "नतीजे दिखाना"]),
                ("हर घर", &["कचरा अलग करना", "पानी बचाना"]),
            ],
        ),
    ],
    number: [
        "पिछली गर्मियों में कुएँ",
        "40%",
        "कुओं में इतना नाइट्रेट था कि वह छोटे बच्चों के लिए ठीक नहीं",
    ],
    table: (
        "पानी में क्या मिला",
        &[
            &["जगह", "क्या मिला", "क्या करना है"],
            &["ऊपर का कुआँ", "खेतों से आया नाइट्रेट", "कम खाद, और घास की एक पट्टी"],
            &["नदी", "प्लास्टिक और तेल", "पुल पर एक जाली"],
            &["स्कूल", "कुछ नहीं", "जाँच जारी रखें"],
        ],
    ),
    picture: (
        "गाँव के ऊपर की नदी",
        &[
            "यहाँ पानी अब भी साफ़ है और उसमें मछलियाँ रहती हैं",
            "दो किलोमीटर नीचे एक भी नहीं है",
        ],
    ),
    title: [
        "सवाल और सुझाव",
        "जो भी पूछा जाएगा, हम उसे लिखेंगे और अगली बार जवाब देंगे",
    ],
    last: ["धन्यवाद", "अगली बैठक वसंत में होगी"],
    notes: "कुएँ की तस्वीर से शुरू करें।\nपूछें कि किसने अपने पानी की जाँच कराई है।",
};

pub const TAMIL: Texts = Texts {
    language: "tamil",
    name: "நீர் மாசுபாடு",
    first: [
        "ஒவ்வொரு கிராமத்திற்கும் சுத்தமான நீர்",
        "அழுக்கு எங்கிருந்து வருகிறது, நாம் ஒவ்வொருவரும் என்ன செய்யலாம்",
    ],
    points: (
        "அழுக்கு எங்கிருந்து வருகிறது",
        &[
            "வீடுகளின் கழிவு நீர் சுத்திகரிக்கப்படாமல் ஆற்றில் கலக்கிறது",
            "மழை வயல்களின் உரத்தைக் கிணறுகளுக்குக் கொண்டு செல்கிறது",
            "பிளாஸ்டிக் கண்ணுக்குத் தெரியாத துண்டுகளாக உடைகிறது",
        ],
    ),
    long: (
        "நாளை முதல் எல்லோரும் செய்யக்கூடியவை",
        &[
            "பழைய மருந்துகளையும் வண்ணப்பூச்சுகளையும் சேகரிப்பு இடத்தில் கொடுங்கள், தரையில் ஊற்றாதீர்கள்",
            "துணி துவைக்கும் தூளில் பாதி அளவே போதும், இங்குள்ள நீர் மென்மையானது",
            "விலங்குகள் கிணற்றின் அருகே வராமல் பத்து அடி தூரத்தில் வேலி அமையுங்கள்",
            "மூன்று நாட்களுக்கு மழை இல்லாதபோது மட்டும் உரம் இடுங்கள், அளவை எழுதி வையுங்கள்",
            "குழாயில் நீர் கசிந்தால் உடனே அலுவலகத்திற்குச் சொல்லுங்கள், இரவிலும் விடுமுறையிலும்",
            "ஒவ்வொரு மாதமும் முதல் சனிக்கிழமை ஆற்றங்கரையைச் சுத்தம் செய்ய வாருங்கள்",
        ],
    ),
    columns: [
        (
            "இன்றும் ஐந்து ஆண்டுகளில்",
            "ஊராட்சி முடிவு செய்தவை",
            &[
                (
                    "இன்று",
                    &[
                        "பத்தில் நான்கு கிணறுகளில் சோதனை",
                        "கழிவு நீர் ஆற்றில் கலக்கிறது",
                        "முடிவுகளை யாரும் எழுதுவதில்லை",
                    ],
                ),
                (
                    "ஐந்து ஆண்டுகளில்",
                    &[
                        "ஆண்டுக்கு இருமுறை எல்லாக் கிணறுகளிலும் சோதனை",
                        "கழிவு நீரைச் சுத்திகரிக்கும் நிலையம்",
                    ],
                ),
            ],
        ),
        (
            "யார் என்ன செய்வார்கள்",
            "",
            &[
                ("ஊராட்சி", &["சோதனைச் செலவு", "நிலையம் கட்டுவது"]),
                ("பள்ளி", &["வாரந்தோறும் ஆற்றில் சோதனை", "முடிவுகளைக் காட்டுவது"]),
                ("ஒவ்வொரு வீடும்", &["குப்பையைப் பிரிப்பது", "நீரைச் சேமிப்பது"]),
            ],
        ),
    ],
    number: [
        "கடந்த கோடையில் கிணறுகள்",
        "40%",
        "கிணறுகளில் சிறு குழந்தைகளுக்கு ஏற்றதை விட அதிக நைட்ரேட் இருந்தது",
    ],
    table: (
        "நீரில் என்ன இருந்தது",
        &[
            &["இடம்", "என்ன இருந்தது", "என்ன செய்யலாம்"],
            &[
                "மேல் கிணறு",
                "வயல்களிலிருந்து நைட்ரேட்",
                "குறைந்த உரம், ஒரு புல் வரப்பு",
            ],
            &["ஆறு", "பிளாஸ்டிக், எண்ணெய்", "பாலத்தில் ஒரு வலை"],
            &["பள்ளி", "எதுவும் இல்லை", "சோதனையைத் தொடர்வது"],
        ],
    ),
    picture: (
        "கிராமத்திற்கு மேலே ஆறு",
        &[
            "இங்கே நீர் இன்னும் தெளிவாக உள்ளது, மீன்கள் வாழ்கின்றன",
            "இரண்டு கிலோமீட்டர் கீழே ஒன்று கூட இல்லை",
        ],
    ),
    title: [
        "கேள்விகளும் யோசனைகளும்",
        "எல்லாவற்றையும் எழுதி, அடுத்த முறை பதில் சொல்வோம்",
    ],
    last: ["நன்றி", "அடுத்த கூட்டம் வசந்த காலத்தில்"],
    notes: "கிணற்றின் படத்துடன் தொடங்குங்கள்.\nயார் தங்கள் நீரைச் சோதித்தார்கள் என்று கேளுங்கள்.",
};

pub const ARABIC: Texts = Texts {
    language: "arabic",
    name: "تلوث المياه",
    first: [
        "مياه نظيفة لكل قرية",
        "من أين يأتي التلوث، وماذا يستطيع كل واحد منا أن يفعل",
    ],
    points: (
        "من أين يأتي التلوث",
        &[
            "تصل مياه الصرف من البيوت إلى النهر دون معالجة",
            "يحمل المطر السماد من الحقول إلى الآبار",
            "يتفتت البلاستيك إلى قطع لا يراها أحد",
        ],
    ),
    long: (
        "ماذا يستطيع كل شخص أن يفعل ابتداء من الغد",
        &[
            "خذوا الأدوية القديمة والدهانات إلى مكان الجمع، ولا تسكبوها في الحوض أو على الأرض أبدا",
            "استعملوا نصف كمية مسحوق الغسيل المكتوبة على العلبة، فالماء هنا ليس قاسيا",
            "أبعدوا الحيوانات عن الآبار بسياج يبعد عشر خطوات عن الماء على الأقل",
            "ضعوا السماد فقط عندما لا يتوقع المطر لثلاثة أيام، واكتبوا الكمية",
            "أخبروا المكتب فورا عندما يتسرب الماء من أنبوب، حتى في الليل وفي العطلة",
            "شاركوا في تنظيف ضفة النهر في أول سبت من كل شهر",
        ],
    ),
    columns: [
        (
            "اليوم وبعد خمس سنوات",
            "ما قرره المجلس",
            &[
                (
                    "اليوم",
                    &[
                        "تفحص أربع آبار من كل عشر",
                        "تجري مياه الصرف إلى النهر",
                        "لا أحد يكتب النتائج",
                    ],
                ),
                (
                    "بعد خمس سنوات",
                    &["تفحص كل بئر مرتين في السنة", "محطة تنظف مياه الصرف"],
                ),
            ],
        ),
        (
            "من يفعل ماذا",
            "",
            &[
                ("المجلس", &["يدفع ثمن الفحوص", "يبني المحطة"]),
                ("المدرسة", &["تفحص النهر كل أسبوع", "تعرض النتائج"]),
                ("كل بيت", &["يفرز النفايات", "يوفر الماء"]),
            ],
        ),
    ],
    number: [
        "الآبار في الصيف الماضي",
        "40%",
        "من الآبار كان فيها نترات أكثر مما هو صحي للأطفال الصغار",
    ],
    table: (
        "ماذا وجد في الماء",
        &[
            &["المكان", "ماذا وجد", "ماذا يساعد"],
            &[
                "البئر العليا",
                "نترات من الحقول",
                "سماد أقل، وشريط من العشب",
            ],
            &["النهر", "بلاستيك وزيت", "شبكة عند الجسر"],
            &["المدرسة", "لا شيء", "مواصلة الفحص"],
        ],
    ),
    picture: (
        "النهر فوق القرية",
        &[
            "هنا ما زال الماء صافيا وتعيش فيه الأسماك",
            "بعد كيلومترين لا توجد أي سمكة",
        ],
    ),
    title: [
        "أسئلة وأفكار",
        "نجمع كل ما يقال، ونجيب عنه في المرة القادمة",
    ],
    last: ["شكرا لكم", "الاجتماع القادم في الربيع"],
    notes: "ابدأ بصورة البئر.\nاسأل من فحص ماءه، وانتظر الجواب.",
};
