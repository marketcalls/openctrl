//! A presentation from the order to the finished file, by voice and by a coding agent. Only the screen, the app and the AI are pretended.
//! The file is a real one, and another reader than the part that wrote it says what stands on its slides.

use super::*;
use openctrl_bench::slides::read;
use openctrl_core::ai::Step;
use std::path::Path;

const ENGLISH: [&str; 24] = [
    "Clean water",
    "Clean water for everyone",
    "A short talk",
    "Where the dirt comes from",
    "Rain washes it off the roads",
    "Farms & factories add more",
    "Two kinds of water",
    "Salty",
    "The sea",
    "Fresh",
    "Rivers and wells",
    "How much is fresh?",
    "of all water on Earth",
    "What a house needs",
    "Use",
    "Liters",
    "Shower",
    "Kitchen",
    "What rivers carry",
    "Sand, leaves and what people throw away",
    "What helps",
    "Filters and fewer bottles",
    "Begin today",
    "Begin with the river behind the school.",
];

const HINDI: [&str; 24] = [
    "साफ पानी",
    "सबके लिए साफ पानी",
    "एक छोटी बात",
    "गंदगी कहाँ से आती है",
    "बारिश उसे सड़कों से बहा लाती है",
    "खेत और कारखाने उसे बढ़ाते हैं",
    "दो तरह का पानी",
    "खारा",
    "समुद्र",
    "मीठा",
    "नदियाँ और कुएँ",
    "मीठा पानी कितना है?",
    "धरती के सारे पानी का",
    "एक घर को कितना चाहिए",
    "काम",
    "लीटर",
    "नहाना",
    "रसोई",
    "नदियाँ क्या बहाती हैं",
    "रेत, पत्ते और लोगों का फेंका हुआ कचरा",
    "क्या काम आता है",
    "छन्नी और कम बोतलें",
    "आज से शुरू करें",
    "स्कूल के पीछे वाली नदी से शुरू करें।",
];

const TAMIL: [&str; 24] = [
    "சுத்தமான தண்ணீர்",
    "எல்லோருக்கும் சுத்தமான தண்ணீர்",
    "ஒரு சின்ன உரை",
    "அழுக்கு எங்கிருந்து வருகிறது",
    "மழை அதைச் சாலையிலிருந்து அடித்து வருகிறது",
    "வயல்களும் ஆலைகளும் அதைக் கூட்டுகின்றன",
    "இரண்டு வகைத் தண்ணீர்",
    "உப்பு",
    "கடல்",
    "நன்னீர்",
    "ஆறுகளும் கிணறுகளும்",
    "நன்னீர் எவ்வளவு?",
    "பூமியின் எல்லாத் தண்ணீரிலும்",
    "ஒரு வீட்டுக்கு எவ்வளவு வேண்டும்",
    "வேலை",
    "லிட்டர்",
    "குளியல்",
    "சமையல்",
    "ஆறுகள் என்ன சுமக்கின்றன",
    "மணல், இலைகள், மக்கள் எறியும் குப்பை",
    "எது உதவும்",
    "வடிகட்டிகளும் குறைந்த புட்டிகளும்",
    "இன்றே தொடங்குவோம்",
    "பள்ளிக்குப் பின்னால் உள்ள ஆற்றிலிருந்து தொடங்குங்கள்.",
];

/// Eight slides, of every kind that there is without a picture.
fn eight(words: &[&str; 24]) -> Vec<Value> {
    let [
        _,
        title,
        under,
        dirt,
        rain,
        farms,
        kinds,
        salty,
        sea,
        fresh,
        rivers,
        much,
        about,
        rest @ ..,
    ] = words;
    let [
        needs,
        head,
        liters,
        shower,
        kitchen,
        carry,
        sand,
        helps,
        filters,
        today,
        notes,
    ] = rest;
    vec![
        json!({ "title": title, "under": under }),
        json!({ "title": dirt, "points": [rain, farms], "notes": notes }),
        json!({ "title": kinds, "columns": [
            { "title": salty, "points": [sea] },
            { "title": fresh, "points": [rivers] },
        ] }),
        json!({ "title": much, "number": { "value": "3 %", "about": about } }),
        json!({ "title": needs, "table": [[head, liters], [shower, "60"], [kitchen, "20"]] }),
        json!({ "title": carry, "points": [sand] }),
        json!({ "title": helps, "points": [filters], "title_size": "smaller" }),
        json!({ "title": today }),
    ]
}

/// What was asked for stands there, and nothing else but the name and the number at the foot.
fn holds(file: &Path, name: &str, wanted: &[Value]) {
    fn texts(value: &Value, all: &mut Vec<String>) {
        match value {
            Value::String(text) => all.push(text.clone()),
            Value::Array(list) => list.iter().for_each(|it| texts(it, all)),
            Value::Object(parts) => {
                let on_slide = |it: &&String| !["notes", "title_size"].contains(&it.as_str());
                let parts = parts.iter().filter(|(part, _)| on_slide(part));
                parts.for_each(|(_, it)| texts(it, all));
            }
            _ => panic!("{value}"),
        }
    }
    let slides = read(&std::fs::read(file).unwrap()).expect("a whole presentation");
    assert_eq!(slides.len(), wanted.len());
    for ((number, slide), wanted) in (1..).zip(&slides).zip(wanted) {
        let mut all = Vec::new();
        texts(wanted, &mut all);
        let foot = [name.to_owned(), format!("{number}")];
        let mut found: Vec<_> = slide.texts.clone();
        for text in &all {
            let place = found.iter().position(|it| it == text);
            found.remove(place.unwrap_or_else(|| panic!("{text} is not on {slide:?}")));
        }
        assert!(found.iter().all(|it| foot.contains(it)), "{found:?}");
        let notes = wanted["notes"].as_str().map(str::to_owned);
        assert_eq!(slide.notes, Vec::from_iter(notes));
        let rows = wanted["table"].as_array().into_iter().flatten();
        let cells = rows.flat_map(|row| row.as_array().unwrap());
        let cells: Vec<_> = cells.map(|cell| cell.as_str().unwrap()).collect();
        assert_eq!(slide.cells, cells);
    }
}

/// As the words of an AI arrive.
fn replies(desk: &Desk, reply: &[Value]) {
    let steps = (1..).zip(reply).map(|(number, step)| {
        let mut step = step.clone();
        step["n"] = number.into();
        let read = openctrl_core::steps::read(number, &step.to_string());
        read.unwrap_or_else(|| panic!("{step}"))
    });
    let steps: Vec<Step> = steps.collect();
    desk.tools.0.replies.lock().unwrap().push_back(Ok(steps));
}

fn done(text: &str) -> Value {
    json!({ "do": "done", "text": text })
}

fn with_app(name: &str, questions: bool) -> (Desk, Computer) {
    let (desk, computer) = (Desk::allowed(), Computer::default());
    *desk.tools.0.no_questions.lock().unwrap() = !questions;
    *desk.tools.0.slides.lock().unwrap() = Some(computer.slides());
    computer.0.app.lock().unwrap().as_mut().unwrap().name = name.into();
    (desk, computer)
}

/// The owner's own words, in three languages, and with the name of the app instead of the word for it. An AI that begins with an outline
/// and a question is sent back, in both modes, and the person hears nothing of that.
#[test]
fn whoever_orders_a_presentation_gets_a_finished_file() {
    let english = "Make a PPT with eight slides about water pollution.";
    let orders = [
        (Wish::spoken(english, None), ENGLISH),
        (
            Wish::spoken("पानी के प्रदूषण पर आठ स्लाइड का एक पीपीटी बनाओ।", None),
            HINDI,
        ),
        (
            Wish::spoken(
                "தண்ணீர் மாசு பத்தி எட்டு ஸ்லைடு வச்சு ஒரு பிபிடி பண்ணு.",
                Some(english),
            ),
            TAMIL,
        ),
        (
            Wish::spoken("Make a Lampmaker about water pollution.", None),
            ENGLISH,
        ),
        (Wish::spoken("पानी के प्रदूषण पर एक लैंपमेकर बनाओ।", None), HINDI),
    ];
    for (order, words) in &orders {
        for questions in [false, true] {
            let (desk, computer) = with_app("Lampmaker", questions);
            let (name, slides) = (words[0], eight(words));
            let outline = slides.iter().map(|it| it["title"].as_str().unwrap());
            let outline = outline.collect::<Vec<_>>().join("\n");
            replies(
                &desk,
                &[
                    json!({ "do": "say", "text": outline }),
                    json!({ "do": "ask", "question": "How many slides, and which style?", "choices": [] }),
                ],
            );
            let makes = json!({ "do": "make_slides", "name": name, "slides": slides });
            replies(&desk, &[makes, done("It is open.")]);
            computer.shows_what_opens(&desk.tools);
            assert_eq!(desk.says(order.clone()), "It is open", "{}", order.words);
            assert_eq!(*desk.tools.0.asked.lock().unwrap(), 2);
            assert_eq!(computer.opened(), [format!("{name} in Lampmaker")]);
            assert_eq!(computer.files("documents"), [format!("{name}.pptx")]);
            let file = computer.documents().join(format!("{name}.pptx"));
            holds(&file, name, &slides);
        }
    }
}

/// One file goes from the first order over a change, a second file and "undo that" back to where it was.
#[test]
fn a_change_a_second_file_and_undo_leave_the_right_files() {
    let (desk, computer) = with_app("Slide Studio", false);
    let mut slides = eight(&ENGLISH);
    let name = ENGLISH[0];
    let (file, beside) = (
        computer.documents().join(format!("{name}.pptx")),
        computer.documents().join(format!("{name} (2).pptx")),
    );
    let order = |words: &str, step: Value| {
        replies(&desk, &[step, done("That is done.")]);
        computer.shows_what_opens(&desk.tools);
        assert_eq!(desk.says(Wish::spoken(words, None)), "That is done");
    };
    let makes = json!({ "do": "make_slides", "name": name, "slides": slides });
    order(
        "make a presentation with eight slides about clean water",
        makes,
    );

    let wells = json!({ "title": "Wells", "points": ["A hole with a purpose"] });
    order(
        "add a slide about wells after slide 3",
        json!({ "do": "change_slides", "changes": [{ "slide": 3, "what": "add_after", "with": wells }] }),
    );
    slides.insert(3, wells);
    holds(&file, name, &slides);

    let old = slides.clone();
    order(
        "make the title on slide 1 shorter and don't save over the old one",
        json!({ "do": "change_slides", "changes": [{ "slide": 1, "what": "change", "with": { "title": "Water" } }] }),
    );
    slides[0]["title"] = "Water".into();
    holds(&file, name, &old);
    holds(&beside, name, &slides);

    *desk.tools.0.front_id.lock().unwrap() = None;
    assert!(
        desk.says("undo that")
            .starts_with("“Clean water (2)” is in the")
    );
    assert_eq!(computer.files("documents"), ["Clean water.pptx"]);
    holds(&file, name, &old);
    assert_eq!(desk.says("do it again"), "“Clean water (2)” is back");
    holds(&beside, name, &slides);
    // Something else was in front by then, so nothing more came to the front.
    assert_eq!(
        computer.opened(),
        [
            "Clean water in Slide Studio",
            "Clean water in Slide Studio",
            "Clean water (2) in Slide Studio"
        ]
    );
}

/// The same from a coding agent: three calls for one file, in the words that its helper passes on as they are. The person takes it back by
/// voice.
#[test]
fn a_coding_agent_makes_the_same_file_in_portions() {
    for questions in [false, true] {
        let (mut desk, computer) = with_app("Slide Studio", questions);
        let (name, mut slides) = (ENGLISH[0], eight(&ENGLISH));
        let file = computer.documents().join(format!("{name}.pptx"));
        let call = |desk: &mut Desk, step: Value| {
            let reply = desk.call(steps([step])).join().unwrap();
            assert!(!reply.failed, "{}", reply.text);
            assert!(matches!(desk.next(), Scene::Done { .. }));
            reply.text
        };
        let portion = |slides: &[Value], more: bool| json!({ "do": "make_slides", "name": name, "slides": slides, "more": more });
        call(&mut desk, portion(&slides[..5], true));
        holds(&file, name, &slides[..5]);
        assert!(computer.opened().is_empty());
        computer.shows_what_opens(&desk.tools);
        call(&mut desk, portion(&slides[5..], false));
        holds(&file, name, &slides);
        assert_eq!(computer.opened(), ["Clean water in Slide Studio"]);

        let told = call(&mut desk, json!({ "do": "read_slides", "name": name }));
        for title in slides.iter().map(|it| it["title"].as_str().unwrap()) {
            assert!(told.contains(title), "{title} is not in {told}");
        }
        computer.shows_what_opens(&desk.tools);
        call(
            &mut desk,
            json!({ "do": "change_slides", "name": name, "changes": [{ "slide": 8, "what": "remove" }] }),
        );
        let before = slides.clone();
        slides.truncate(7);
        holds(&file, name, &slides);

        *desk.tools.0.front_id.lock().unwrap() = None;
        assert_eq!(desk.says("undo that"), "“Clean water” is as it was before");
        holds(&file, name, &before);
    }
}

/// Slides of an agent, one call after the other.
struct Calls {
    desk: Desk,
    computer: Computer,
}

impl Calls {
    fn new() -> Calls {
        let (desk, computer) = with_app("Slide Studio", false);
        Calls { desk, computer }
    }

    fn sends(&mut self, step: Value) {
        self.desk.does(steps([step]));
    }

    fn portion(&mut self, titles: [&str; 2], more: bool) {
        let slides = titles.map(|it| json!({ "title": it }));
        if !more {
            self.computer.shows_what_opens(&self.desk.tools);
        }
        self.sends(json!({ "do": "make_slides", "name": "Maps", "slides": slides, "more": more }));
        *self.desk.tools.0.front_id.lock().unwrap() = None;
    }

    fn reads(&mut self) {
        self.sends(json!({ "do": "read_slides" }));
    }
}

#[test]
fn an_agent_that_only_reads_leaves_undo_that_as_it_was() {
    let mut calls = Calls::new();
    calls.portion(["Rivers", "Lakes"], false);
    calls.reads();
    calls.desk.does(see());
    assert!(calls.desk.says("undo that").starts_with("“Maps” is in the"));
    assert!(calls.computer.files("documents").is_empty());
    assert_eq!(calls.desk.says("do it again"), "“Maps” is back");
}

/// One presentation stays one deed, whatever the agent does between its portions.
#[test]
fn what_an_agent_does_between_two_portions_does_not_cut_the_deed() {
    let mut calls = Calls::new();
    calls.portion(["Rivers", "Lakes"], true);
    calls.reads();
    calls.sends(press());
    calls.portion(["Seas", "Ice"], false);
    assert!(calls.desk.says("undo that").starts_with("“Maps” is in the"));
    assert!(calls.computer.files("documents").is_empty());
}

/// The slides are what can be taken back, and the person hears what stays.
#[test]
fn what_else_an_agent_did_is_told_after_undo_that() {
    let mut calls = Calls::new();
    calls.portion(["Rivers", "Lakes"], false);
    calls.sends(press());
    let (show, mut scenes) = Show::new();
    calls.desk.engine.submit(&"undo that".into(), show);
    let told = loop {
        match block_on(scenes.next()) {
            Some(Scene::Working(_)) => {}
            Some(Scene::Answer { title, text, .. }) => break format!("{title}\n{text}"),
            other => panic!("{other:?}"),
        }
    };
    assert!(told.starts_with("“Maps” is in the"), "{told}");
    assert!(
        told.contains("What else A coding agent did stays"),
        "{told}"
    );
    assert!(calls.computer.files("documents").is_empty());
}

/// Nobody else says it: the agent has gone, or has forgotten it.
#[test]
fn the_person_hears_where_slides_are_whose_last_portion_never_comes() {
    let mut calls = Calls::new();
    let (desk, computer) = (
        Desk::made(|it| it.thinks = Duration::from_millis(400)),
        &calls.computer,
    );
    *desk.tools.0.no_questions.lock().unwrap() = true;
    *desk.tools.0.slides.lock().unwrap() = Some(computer.slides());
    calls.desk = desk;
    calls.portion(["Rivers", "Lakes"], true);
    // No longer than that, or the test would wait forever for a bar that says nothing.
    let until = Instant::now() + Duration::from_secs(60);
    let mut scenes = loop {
        match calls.desk.visits.try_recv() {
            Ok(scenes) => break scenes,
            Err(_) => assert!(Instant::now() < until, "nobody says anything"),
        }
        thread::sleep(Duration::from_millis(5));
    };
    let Some(Scene::Done { text, undo, .. }) = block_on(scenes.next()) else {
        panic!("nobody says anything");
    };
    assert_eq!(text, "“Maps” is in Documents, with 2 slides.");
    assert!(undo.is_some() && calls.computer.opened().is_empty());
    // And only once. The agent can still go on.
    calls.portion(["Seas", "Ice"], false);
    assert_eq!(calls.computer.opened(), ["Maps in Slide Studio"]);
    thread::sleep(Duration::from_millis(900));
    assert!(calls.desk.visits.try_recv().is_err());
    assert!(calls.desk.says("undo that").starts_with("“Maps” is in the"));
}
