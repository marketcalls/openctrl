//! A button that openctrl cannot read. Only what stands around it can say that it is one of the four kinds: a total, a message that
//! is ready to go, or a dialog that deletes something.

use super::super::Question;
use super::super::draw::is_painted;
use super::super::foreign;
use super::super::judge::Judge;
use super::super::meaning::{self, Kind, Meaning};
use super::super::names;
use super::super::opening::types;
use super::super::ordered::is_in;
use super::super::question::has_ending;
use super::super::unasked::Act;
use super::{Sensitive, has};
use crate::action::Action;
use crate::screen::Role;

/// A sign for it stands on the button instead of a word.
const BIN: char = '\u{1f5d1}';

/// What the texts of a dialog say in other languages. They have other forms of the words than the buttons: "will be deleted"
/// beside "delete". Any word that begins like one of these counts.
const ANNOUNCED: &[(Sensitive, &str)] = &[
    (
        Sensitive::Pays,
        "bezahlt abgebucht berechnet payé débité pagará cobrará cobrado pagato addebitat betaald оплачен списан 支払 支付 구매 결제 \
         भुगतान पेमेंट पैसे পেমেন্ট টাকা ચુકવણી ਭੁਗਤਾਨ செலுத்த చెల్లించ ಪಾವತಿ പണമടയ്ക്ക",
    ),
    (
        Sensitive::Deletes,
        "gelöscht entfernt supprimé effacé eliminará eliminado borrará borrado excluído apagado eliminato cancellato verwijderd \
         usunięt silinecek raderas удален удалён حذف 削除 删除 刪除 삭제 हटाई हटाए हटाया हटा मिटा डिलीट काढून মুছে মোছা કાઢી ਮਿਟਾ ਹਟਾ \
         நீக்க அழிக்க తొలగించ ಅಳಿಸ ഇല്ലാതാക്ക ହଟା",
    ),
    (
        Sensitive::Sends,
        "gesendet verschickt envoyé enviará enviado inviato verzonden отправлен 送信 发送 發送 전송 भेजा भेजी भेजे पाठव পাঠান মেসেজ \
         મોકલ ਭੇਜ அனுப்ப పంప ಕಳುಹಿಸ അയയ്ക്ക",
    ),
];

impl Judge<'_> {
    pub(super) fn what_is_around(&self, question: &Question) -> Option<Sensitive> {
        let drags = matches!(self.action, Action::Drag { .. } | Action::DragAt { .. });
        if drags && let Some(kind) = self.what_takes_the_file() {
            return Some(kind);
        }
        let control = self.target.control.as_ref();
        let name = control.map(|it| it.name.as_str()).unwrap_or_default();
        // Where mail is listed, a letter is a command, and "#" deletes what is selected.
        let number_sign = matches!(self.action, Action::Key(_, keys) if keys.key.trim() == "#");
        if number_sign && self.among_messages() && !control.is_some_and(|it| types(it.role)) {
            return Some(Sensitive::Deletes);
        }
        let says_it = name.contains(BIN) || says_yes_to_something(name);
        if says_it && self.presses_something() {
            return Some(Sensitive::Deletes);
        }
        let around = match control {
            Some(control) => self.texts_around(control),
            None => self.target.around.iter().map(String::as_str).collect(),
        };
        let texts = || around.iter().copied();
        let said = match () {
            _ if self.asks_something() => self.what_the_dialog_says(&around),
            _ if is_painted(control) && self.presses_something() => self.what_is_painted(question),
            _ => None,
        };
        said.or_else(|| match self.presses_something() {
            true if meaning::names_a_total(texts()) => Some(Sensitive::Pays),
            true if self.among_messages() && self.is_written() => Some(Sensitive::Sends),
            true => texts().find_map(said_in_another_language),
            false => None,
        })
    }

    fn what_the_dialog_says(&self, around: &[&str]) -> Option<Sensitive> {
        let texts = || around.iter().copied();
        // What ends like a sentence, and what stands above all else. Everything else can be the name of another button.
        let sentences = texts().flat_map(meaning::sentences);
        let sentences = sentences.filter(|it| it.ends_with(['.', '?', '!']));
        let mut all = texts().take(1).chain(sentences);
        let mut said = || all.find_map(|it| self.sensitive_name(it));
        let starts_a_program = || {
            let from_the_web =
                |it: &str| it.to_lowercase().contains("downloaded from the internet");
            meaning::warns_about_a_file(texts()) || texts().any(from_the_web)
        };
        let ends_for_everybody = || {
            texts().any(|text| {
                let words = names::read(text).words;
                has(&words, "everyone everybody") && has(&words, "end close leave remove")
            })
        };
        // On a Mac, Command and D press "Don't save".
        let by_key = || match self.action {
            Action::Key(..) => texts().find_map(|text| self.sensitive_name(text)),
            _ => None,
        };
        let costs = || texts().any(meaning::names_a_price);
        self.hinted(around)
            .or_else(&mut said)
            .or_else(|| ends_for_everybody().then_some(Sensitive::ChangesAccess))
            .or_else(|| starts_a_program().then_some(Sensitive::ChangesAccess))
            .or_else(|| costs().then_some(Sensitive::Pays))
            .or_else(by_key)
    }

    /// No list has it, so the question is all that says what stood there.
    fn what_is_painted(&self, question: &Question) -> Option<Sensitive> {
        let pressed = question.title.split(['\u{201c}', '\u{201d}']).nth(1);
        let about = question.about.lines();
        let place = about.clone().count().saturating_sub(1);
        let about = about.take(place).filter(|it| !it.starts_with("openctrl "));
        let texts: Vec<_> = pressed.into_iter().chain(about).collect();
        self.hinted(&texts)
            .or_else(|| texts.iter().find_map(|text| self.sensitive_name(text)))
    }

    fn hinted(&self, texts: &[&str]) -> Option<Sensitive> {
        let hint = meaning::hint(texts.iter().copied())?;
        self.sensitive_act(&Act::in_dialog(hint.kind, hint.order.as_deref()))
    }

    /// What a button of this name would do.
    fn sensitive_name(&self, name: &str) -> Option<Sensitive> {
        let risk = meaning::risk(&names::read(name))?;
        self.sensitive_act(&Act::named(risk.kind, Some(name)))
    }

    /// Whether others get a file that is dropped there. In a list it is only sorted.
    fn what_takes_the_file(&self) -> Option<Sensitive> {
        const OTHERS: &str = "public shared everyone everybody anyone team";
        let onto = self.target.drop.as_ref()?;
        let from = self.target.control.as_ref();
        let is_file = from.is_some_and(|it| has_ending(it.name.trim()));
        let in_a_list = matches!(onto.role, Role::Row | Role::Cell | Role::List | Role::Table);
        let goes_out = self.among_messages()
            || has(&names::read(&onto.name).words, OTHERS)
            || is_file && self.in_browser() && !in_a_list;
        goes_out.then_some(Sensitive::Sends)
    }

    fn presses_something(&self) -> bool {
        let control = self.target.control.as_ref();
        let is_button = control.is_none_or(|control| {
            matches!(
                control.role,
                Role::Button
                    | Role::Link
                    | Role::MenuItem
                    | Role::Image
                    | Role::Group
                    | Role::Other
            )
        });
        let presses = match self.action {
            Action::Press(_)
            | Action::Also(_)
            | Action::DoubleClick(_)
            | Action::ClickAt { .. }
            | Action::DragAt { .. } => true,
            Action::Key(_, keys) => is_in("return enter space", keys.key.trim()),
            _ => false,
        };
        is_button && presses
    }
}

/// "Yes, end it" and "Confirm flight change". It is the last step of something, whatever that is.
fn says_yes_to_something(name: &str) -> bool {
    const LITTLE: &str = "yes y yep continue proceed confirm accept agree sure ok okay on lets with i im am a to all and the now \
                          please this do that terms go ahead it";
    let name = names::read(name);
    let says_yes = name
        .words
        .first()
        .is_some_and(|it| is_in("yes confirm", it));
    says_yes
        && meaning::of(&name) == Meaning::Agrees
        && !name.words.iter().all(|word| is_in(LITTLE, word))
}

fn said_in_another_language(text: &str) -> Option<Sensitive> {
    let named = foreign::find(&names::read(text)).and_then(|it| it.kind);
    let named = named.and_then(|kind| match kind {
        Kind::Pay | Kind::Buy => Some(Sensitive::Pays),
        Kind::Delete | Kind::Uninstall | Kind::Discard | Kind::Replace | Kind::Cancel => {
            Some(Sensitive::Deletes)
        }
        Kind::Send | Kind::Share => Some(Sensitive::Sends),
        Kind::Allow | Kind::Install => Some(Sensitive::ChangesAccess),
        _ => None,
    });
    named.or_else(|| announced(text))
}

fn announced(text: &str) -> Option<Sensitive> {
    let small = text.to_lowercase();
    // The other ones write some words without a space between them.
    let is_latin = |word: &str| word.chars().all(|c| c < '\u{250}');
    let begins = |word: &str| {
        let mut words = small.split(|c: char| !c.is_alphabetic());
        words.any(|it| it.starts_with(word))
    };
    let says = |word: &str| match is_latin(word) {
        true => begins(word),
        false => small.contains(word),
    };
    let mut all = ANNOUNCED.iter();
    let found = all.find(|(_, words)| words.split_whitespace().any(says));
    found.map(|(kind, _)| *kind)
}
