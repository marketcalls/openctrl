//! What the texts and parts of a window mean, whichever system it is on.

use openctrl_core::safety::is_postal_code;
use openctrl_core::screen::before;

/// What something is for the things inside and around it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    /// An open menu.
    Menu,
    Dialog,
    Form,
    Toolbar,
    /// A web page, also one inside another.
    Page,
    /// Of a list or a table.
    Row,
    /// A field that finds things and sends nothing.
    Search,
    #[default]
    Plain,
}

/// A field whose content nobody else may see. Wider than `is_password`, for texts that are only compared or shown and not
/// needed.
pub fn is_secret(name: &str) -> bool {
    const SECRET: [&str; 23] = [
        "password",
        "passcode",
        "passphrase",
        "pin",
        "otp",
        "cvv",
        "cvc",
        "csc",
        "security code",
        "card verification",
        "recovery key",
        "recovery phrase",
        "secret key",
        "private key",
        "one time code",
        "verification code",
        "authentication code",
        "authenticator code",
        "login code",
        "access code",
        "backup code",
        "sms code",
        "digit code",
    ];
    let name = name.to_lowercase();
    let words = name.split(|c: char| !c.is_alphanumeric());
    let words: Vec<_> = words.filter(|it| !it.is_empty()).collect();
    let words = format!(" {} ", words.join(" "));
    SECRET.iter().any(|it| words.contains(&format!(" {it} "))) && !is_postal_code(&name)
}

/// What a text has in the place of something that is no text, such as a person in the line for who gets a message.
pub const STAND_IN: char = '\u{fffc}';

/// Whether this content of a field leaves something out that stands in the field.
pub fn stands_for_more(content: &str) -> bool {
    content.trim().is_empty() || content.contains(STAND_IN)
}

/// In one line, without signs that a person cannot see, and at most this many characters.
pub fn tidy(text: &str, most: usize) -> String {
    let seen = text.chars().filter(|c| !is_hidden(*c)).collect::<String>();
    cut(&seen.split_whitespace().collect::<Vec<_>>().join(" "), most)
}

/// The beginning, with a sign that there is more.
pub fn cut(text: &str, most: usize) -> String {
    match text.chars().nth(most) {
        Some(_) => format!("{}\u{2026}", before(text, most)),
        None => text.into(),
    }
}

/// Signs without a shape, and those that turn the direction of the letters after them.
fn is_hidden(c: char) -> bool {
    c.is_control() && !c.is_whitespace()
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}')
        || matches!(c, '\u{2060}'..='\u{2069}' | '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is private is hidden after this, and nobody recognizes half a card number.
    #[test]
    fn a_text_is_not_cut_within_a_number() {
        let text = "Paid with 4111 1111 1111 1111 in May";
        assert_eq!(tidy(text, 24), "Paid with\u{2026}");
        assert_eq!(tidy(text, 32), "Paid with 4111 1111 1111 1111 in\u{2026}");
        assert_eq!(tidy(text, 40), text);
    }

    #[test]
    fn a_field_for_something_secret_is_known_by_its_name() {
        for name in [
            "CVV",
            "Security code",
            "PIN:",
            "One-time code",
            "Recovery phrase",
            "Enter the 6-digit code",
            "Authentication code",
            "Card verification",
            "UPI PIN",
            "Card PIN code",
            "Enter your ATM PIN code",
        ] {
            assert!(is_secret(name), "{name}");
        }
        for name in [
            "",
            "Name",
            "Shipping",
            "Code",
            "Discount code",
            "Opinion",
            "Key",
            "PIN code",
            "Pincode",
            "Area PIN code",
        ] {
            assert!(!is_secret(name), "{name}");
        }
    }

    #[test]
    fn a_name_cannot_hide_anything_in_signs_that_nobody_sees() {
        assert_eq!(tidy("  Save \n  as\t…\u{200b} ", 50), "Save as …");
        assert_eq!(tidy("De\u{200d}le\u{2060}te", 50), "Delete");
        // Would turn the letters after it around.
        assert_eq!(tidy("Send\u{202e}lecnaC", 50), "SendlecnaC");
        assert_eq!(tidy("Grüße", 3), "Grü…");
        assert_eq!(tidy("Grüße", 5), "Grüße");
    }
}
