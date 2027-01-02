//! The most common orders in Hindi and Tamil, in their own letters and in Latin ones, mixed with English as people speak.

use super::*;
use crate::editor::{Cover, Form, Nth, Use};

fn arrow(settings: Vec<Setting>) -> Vec<Order> {
    vec![put(Tool::Arrow, settings, at("Save"))]
}

fn box_on_save() -> Vec<Order> {
    vec![put(Tool::Shape, vec![Setting::Form(Form::Box)], at("Save"))]
}

fn hide(at: At) -> Vec<Order> {
    vec![put(Tool::Hide, vec![Setting::Cover(Cover::BlackOut)], at)]
}

fn write(text: &str, at: At) -> Vec<Order> {
    vec![put(Tool::Text, vec![words(text)], at)]
}

/// The notes are an app, and nothing of it stands on the picture.
#[test]
fn what_is_written_in_an_app() {
    for text in [
        "notes me likho",
        "notes mein likho",
        "document में लिखो",
        "chat me likho",
        "notes la ezhuthu",
        // "At the bottom" says where in the notes.
        "notes me neeche likho",
        "neeche notes me likho",
        "document में ऊपर लिखो",
        "notes la keezhe ezhuthu",
    ] {
        let said = understand(text, &fresh());
        assert!(!matches!(said, Said::Orders(_)), "{text}: {said:?}");
    }
}

/// Behind a verb of Bengali, "na" says not to do it. In Hindi it is a "please".
#[test]
fn na_can_turn_an_order_round() {
    for text in [
        "isko delete koro na",
        "delete koro na",
        "undo koro na",
        "save koro na",
        "copy koro na",
    ] {
        let said = understand(text, &chosen());
        assert!(!matches!(said, Said::Orders(_)), "{text}: {said:?}");
    }
    let delete = Said::Orders(vec![Order::Delete(Which::Chosen)]);
    for text in ["isko delete karo na", "isko delete koro"] {
        assert_eq!(understand(text, &chosen()), delete, "{text}");
    }
}

#[test]
fn hindi() {
    let it_is = |name: &str| vec![it(vec![ink(name)])];
    let sized = |steps| vec![Order::Resize(Which::Chosen, Steps(steps))];
    let used = |it| vec![Order::Use(it)];
    let beside_save = || beside(at("Save"), Side::Right);
    check(
        &chosen(),
        vec![
            ("Save पर एक लाल arrow लगाओ", arrow(vec![ink("red")])),
            ("Save पर arrow लगा दो।", arrow(vec![])),
            ("Save par ek laal arrow lagao", arrow(vec![ink("red")])),
            ("ek laal arrow Save par lagao", arrow(vec![ink("red")])),
            ("Save pe teer laga do", arrow(vec![])),
            ("Save par arrow add karo", arrow(vec![])),
            ("Save के चारों ओर box बनाओ", box_on_save()),
            ("Save ke charon taraf box banao", box_on_save()),
            ("mail address छुपाओ", hide(At::Private)),
            ("mail address ko chhupa do", hide(At::Private)),
            ("Name ko hide karo", hide(at("Name"))),
            ("Name को छिपाओ", hide(at("Name"))),
            ("click here लिखो", write("click here", At::Free)),
            ("click here likho", write("click here", At::Free)),
            (
                "Save ke paas 'click here' likho",
                write("click here", beside_save()),
            ),
            (
                "click here likho Save ke paas",
                write("click here", beside_save()),
            ),
            ("type karo hello", write("hello", At::Free)),
            ("type pannu hello", write("hello", At::Free)),
            ("type करो hello", write("hello", At::Free)),
            (
                "type karo ki main aa raha hoon",
                write("main aa raha hoon", At::Free),
            ),
            ("click करो लिखो", write("click करो", At::Free)),
            ("click me likho", write("click me", At::Free)),
            ("इसे लाल करो", it_is("red")),
            ("isko neela kar do", it_is("blue")),
            ("isko red karo", it_is("red")),
            ("इसको हरा कर दो", it_is("green")),
            (
                "arrow ko neela karo",
                vec![set(Which::Tool(Tool::Arrow, Nth::Only), vec![ink("blue")])],
            ),
            ("इसे बड़ा करो", sized(1.0)),
            ("isko thoda chhota karo", sized(-0.5)),
            ("thoda bada karo", sized(0.5)),
            ("इसे हटाओ", vec![Order::Delete(Which::Chosen)]),
            ("isko delete karo", vec![Order::Delete(Which::Chosen)]),
            ("number 3 hata do", vec![Order::Delete(number(3))]),
            (
                "doosra arrow hatao",
                vec![Order::Delete(Which::Tool(Tool::Arrow, Nth::Number(2)))],
            ),
            ("sab kuch private chhupao", hide(At::Private)),
            ("isko aur bada karo", sized(1.0)),
            ("isko bahut bada karo", sized(2.0)),
            ("thoda chhota", sized(-0.5)),
            ("laal", it_is("red")),
            (
                "arrow ka rang neela karo",
                vec![set(Which::Tool(Tool::Arrow, Nth::Only), vec![ink("blue")])],
            ),
            ("copy kar lo", used(Use::Copy)),
            (
                "save karke band karo",
                vec![Order::Use(Use::Save(None)), Order::Use(Use::Close)],
            ),
            ("undo करो", vec![Order::Undo(1)]),
            ("वापस करो", vec![Order::Undo(1)]),
            ("copy करो", used(Use::Copy)),
            ("isko copy karo", used(Use::Copy)),
            ("save kar do", used(Use::Save(None))),
            ("इसे save करो", used(Use::Save(None))),
            ("print karo", used(Use::Print)),
            (
                "Save par laal arrow lagao aur copy karo",
                vec![
                    put(Tool::Arrow, vec![ink("red")], at("Save")),
                    Order::Use(Use::Copy),
                ],
            ),
        ],
    );
}

#[test]
fn tamil() {
    let it_is = |name: &str| vec![it(vec![ink(name)])];
    let sized = |steps| vec![Order::Resize(Which::Chosen, Steps(steps))];
    let used = |it| vec![Order::Use(it)];
    let beside_save = || beside(at("Save"), Side::Right);
    check(
        &chosen(),
        vec![
            ("Save-ல ஒரு arrow போடு", arrow(vec![])),
            ("Save மேல ஒரு சிவப்பு arrow போடு", arrow(vec![ink("red")])),
            ("Save mela oru sivappu arrow podu", arrow(vec![ink("red")])),
            ("Save-la arrow podu", arrow(vec![])),
            ("oru sivappu arrow Save mela podu", arrow(vec![ink("red")])),
            ("Save-ஐ சுத்தி box போடு", box_on_save()),
            ("Save சுத்தி ஒரு box போடு", box_on_save()),
            ("mail address-ஐ மறை", hide(At::Private)),
            ("mail address maraichidu", hide(At::Private)),
            ("Name hide பண்ணு", hide(at("Name"))),
            ("Name-ah hide pannu", hide(at("Name"))),
            ("click here எழுது", write("click here", At::Free)),
            ("click here-nu ezhuthu", write("click here", At::Free)),
            (
                "Save பக்கத்துல 'click here' எழுது",
                write("click here", beside_save()),
            ),
            (
                "Save pakkathula click here ezhuthu",
                write("click here", beside_save()),
            ),
            ("இதை சிவப்பாக்கு", it_is("red")),
            ("idha blue-ah maathu", it_is("blue")),
            ("இதை பச்சையா மாத்து", it_is("green")),
            ("idhai sivappu pannu", it_is("red")),
            ("இதை பெருசாக்கு", sized(1.0)),
            ("konjam perusa pannu", sized(0.5)),
            ("கொஞ்சம் சின்னதா பண்ணு", sized(-0.5)),
            ("இதை delete பண்ணு", vec![Order::Delete(Which::Chosen)]),
            ("idha neekku", vec![Order::Delete(Which::Chosen)]),
            ("number 3 delete pannu", vec![Order::Delete(number(3))]),
            ("phone number-a maraichudu", hide(At::Private)),
            ("phone number maraichidunga", hide(At::Private)),
            ("வணக்கம்னு எழுது", write("வணக்கம்", At::Free)),
            (
                "Save-க்கு பக்கத்தில ஒரு box போடு",
                vec![put(
                    Tool::Shape,
                    vec![Setting::Form(Form::Box)],
                    beside_save(),
                )],
            ),
            ("idhai neelamaakku", it_is("blue")),
            ("innum perusa pannu", sized(1.0)),
            ("copy pannidu", used(Use::Copy)),
            ("save pannidunga", used(Use::Save(None))),
            ("undo பண்ணு", vec![Order::Undo(1)]),
            ("copy pannu", used(Use::Copy)),
            ("copy பண்ணுங்க", used(Use::Copy)),
            ("save பண்ணு", used(Use::Save(None))),
            ("idha save pannu", used(Use::Save(None))),
            (
                "Save mela arrow podu, appuram copy pannu",
                vec![put(Tool::Arrow, vec![], at("Save")), Order::Use(Use::Copy)],
            ),
        ],
    );
}

#[test]
fn what_is_no_order_there_either() {
    check_said(
        &chosen(),
        &Said::ForTheAi,
        "type pannu|hide karo|blur karo|write karo|इस तस्वीर को सुंदर बनाओ|is picture ko accha banao|mere paas aao likho|\
            arrow ko mat hatao|indha padatha azhaga maathu",
    );
    check_said(
        &chosen(),
        &Said::NotForTheEditor,
        "Ravi ko mail likho|Mail खोलो और Sam को लिखो|browser खोलो|gaana bajao|mausam kaisa hai|Sam ko mail bhejo|வானிலை என்ன|\
            பாட்டு போடு|time enna|नमस्ते",
    );
}

/// The word for the place and the quotes are no part of the text.
#[test]
fn a_text_goes_where_they_say_without_a_name() {
    for (text, english) in [
        ("ऊपर 'नमस्ते' लिखो", "write “नमस्ते” at the top"),
        ("ऊपर नमस्ते लिखो", "write “नमस्ते” at the top"),
        ("सबसे ऊपर “नमस्ते” लिखो", "write “नमस्ते” at the top"),
        ("नमस्ते नीचे लिखो", "write “नमस्ते” at the bottom"),
        (
            "नीचे बाएँ कोने में नमस्ते लिखो",
            "write “नमस्ते” in the bottom left corner",
        ),
        ("बीच में नमस्ते लिखो", "write “नमस्ते” in the middle"),
        ("दाईं तरफ नमस्ते लिखो", "write “नमस्ते” on the right"),
        ("upar namaste likho", "write “namaste” at the top"),
        ("click me neeche likho", "write “click me” at the bottom"),
        (
            "नमस्ते नीचे बाएँ कोने में लिखो",
            "write “नमस्ते” in the bottom left corner",
        ),
        ("மேலே 'வணக்கம்' எழுது", "write “வணக்கம்” at the top"),
        ("கீழே வணக்கம்னு எழுது", "write “வணக்கம்” at the bottom"),
        ("நடுவுல வணக்கம் எழுது", "write “வணக்கம்” in the middle"),
        ("'வணக்கம்' எழுது", "write “வணக்கம்”"),
        ("'नमस्ते' लिखो", "write “नमस्ते”"),
        ("ऊपर एक arrow लगाओ", "put an arrow at the top"),
    ] {
        let meant = understand(english, &chosen());
        assert!(matches!(meant, Said::Orders(_)), "{english}");
        assert_eq!(understand(text, &chosen()), meant, "{text}");
    }
}

/// It belongs into a document, a mail or a chat. On the picture it would only cover something.
#[test]
fn what_is_written_elsewhere_is_nothing_for_the_picture() {
    for text in [
        "एक नाव के बारे में लंबी कहानी लिखो",
        "मेरे दस्तावेज़ में एक नाव की कहानी लिखो",
        "मेरी डायरी में एक कविता लिखो",
        "एक स्टोरी लिखो",
        "एक चिट्ठी लिखो",
        "मीरा को एक मेल लिखो",
        "मीरा को लिखो कि मैं देर से आऊँगा",
        "मीरा को मैसेज लिखो",
        "ek chitthi likho",
        "ஒரு படகு பத்தி நீளமான கதை எழுது",
        "ஒரு கவிதை எழுது",
        "ஒரு லெட்டர் எழுது",
        "மீராவுக்கு ஒரு மெயில் எழுது",
        "மீராவுக்கு நான் லேட்டா வருவேன்னு எழுது",
        "என் டைரில இன்னைக்கு நடந்ததை எழுது",
    ] {
        assert_eq!(understand(text, &chosen()), Said::NotForTheEditor, "{text}");
    }
    // Whoever says the words exactly wants them on it.
    for text in ["'मेरी कहानी' लिखो", "“லெட்டர்” எழுது"]
    {
        assert_ne!(understand(text, &chosen()), Said::NotForTheEditor, "{text}");
    }
}
