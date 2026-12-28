//! The words that say that a private value is next to them.

use super::find::Kind;
use super::reader::Reader;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq)]
pub enum Label {
    Password,
    /// Too common to count without a colon or an equals sign.
    Pass,
    /// Several words, up to the end of the line.
    Phrase,
    Secret,
    /// So common that only `name=value` counts, with a random value.
    Named,
    Authorization,
    Bearer,
    /// `sure` if it can be nothing but a one-time code.
    Code {
        sure: bool,
    },
    Codes,
    Pin,
    /// In India also what the post calls its six digits.
    PinCode,
    CardCheck,
    /// So many digits, or letters and digits.
    Number(Kind, usize, usize),
    Mixed(usize, usize),
    Iban,
    Aadhaar,
    Social,
    Pan,
    Ifsc,
    Upi,
    /// No secret, although one of its words alone would be one.
    Harmless,
}

/// The words of every label, and in between commas.
const LABELS: &[(Label, &str)] = &[
    (
        Label::Password,
        "password, passwd, passwort, kennwort, pwd, passcode, pass word, contraseña, senha, mot de passe, \
         wachtwoord, wifi key, wi fi key, network key, пароль, पासवर्ड, कूटशब्द, 密码, パスワード",
    ),
    (Label::Pass, "pass, pw, pswd"),
    (
        Label::Phrase,
        "passphrase, pass phrase, seed phrase, recovery phrase, secret phrase, backup phrase, mnemonic phrase, \
         secret recovery phrase",
    ),
    (
        Label::Secret,
        "api key, apikey, api token, api secret, secret, secret key, secret access key, access key, access token, \
         auth token, authtoken, refresh token, session token, id token, csrf token, bot token, token, client secret, \
         private key, encryption key, signing key, license key, licence key, product key, serial key, \
         activation key, activation code, gift card code, gift code, recovery key, auth key, consumer secret, \
         webhook secret",
    ),
    (
        Label::Named,
        "key, sig, signature, session, sessionid, session id, sid, sessid, phpsessid, jsessionid, auth, credential",
    ),
    (Label::Authorization, "authorization"),
    (Label::Bearer, "bearer"),
    (
        Label::Code { sure: true },
        "otp, one time password, one time passcode, one time code, one time pin, verification code, \
         authentication code, authenticator, authorization code, auth code, login code, log in code, sign in code, \
         access code, confirmation code, fa code, mfa code, otp code, sms code, bestätigungscode, ओटीपी",
    ),
    (Label::Code { sure: false }, "code, código, कोड"),
    (
        Label::Codes,
        "backup codes, recovery codes, backup code, recovery code",
    ),
    (
        Label::Pin,
        "pin, mpin, m pin, tpin, upi pin, atm pin, card pin, पिन",
    ),
    (Label::PinCode, "pin code, pincode, पिन कोड"),
    (
        Label::CardCheck,
        "cvv, cvc, cvn, security code, card verification code, card security code, card code",
    ),
    (
        Label::Number(Kind::Card, 12, 19),
        "card number, card no, card num, cardnumber, credit card, debit card, credit card number, debit card number, \
         credit card no, debit card no, cc number, ccnum",
    ),
    (
        Label::Number(Kind::Account, 8, 18),
        "account, acct, a c, bank account",
    ),
    (
        Label::Number(Kind::Account, 6, 18),
        "account number, account no, acc no, acc number, account num, acct no, acct number, a c no, a c number, \
         bank account number, bank account no, routing number, routing no, खाता संख्या",
    ),
    (Label::Number(Kind::Id, 16, 16), "vid, virtual id"),
    (Label::Number(Kind::Account, 6, 6), "sort code"),
    (
        Label::Mixed(6, 9),
        "passport, passport number, passport no, पासपोर्ट",
    ),
    (
        Label::Mixed(8, 20),
        "driving licence, driving license, driver s licence, driver s license, driver license, dl no, voter id, \
         epic no, national id, national id number, identity card, national insurance, national insurance number, \
         tax id, ni number, steuer id, steuernummer, social insurance number",
    ),
    (Label::Iban, "iban"),
    (Label::Aadhaar, "aadhaar, aadhar, adhaar, uidai, आधार"),
    (
        Label::Social,
        "ssn, social security, social security number, social security no",
    ),
    (Label::Pan, "pan, permanent account number, पैन"),
    (Label::Ifsc, "ifsc, ifsc code"),
    (Label::Upi, "upi, vpa"),
    (
        Label::Harmless,
        "postal code, post code, zip code, area code, country code, error code, exit code, status code, \
         response code, http code, return code, reason code, promo code, promotion code, promotional code, \
         discount code, coupon code, referral code, voucher code, offer code, product code, item code, model code, \
         style code, color code, colour code, qr code, bar code, hsn code, sac code, hs code, tax code, gst code, \
         state code, city code, branch code, bank code, swift code, currency code, language code, project code, \
         course code, subject code, class code, building code, dress code, source code, key code, char code, \
         event code, booking code, airport code, flight code, tracking code, order code, stock code, scrip code, \
         department code, cost code, dialing code, dialling code, std code, isd code, vendor code, customer code, \
         employee code, unit code, public key, primary key, foreign key, sort key, cache key, idempotency key, \
         publishable key",
    ),
];

type Labels = HashMap<&'static str, Vec<(Vec<&'static str>, Label)>>;

/// By their first word, the longest ones first.
static BY_WORD: LazyLock<Labels> = LazyLock::new(|| {
    let mut all = Labels::new();
    for (label, names) in LABELS {
        for name in names.split(", ") {
            let mut words = name.split(' ');
            let first = words.next().unwrap_or_default();
            all.entry(first)
                .or_default()
                .push((words.collect(), *label));
        }
    }
    all.values_mut()
        .for_each(|labels| labels.sort_by_key(|(more, _)| std::cmp::Reverse(more.len())));
    all
});

/// All words. `dbPassword`, `DB_PASSWORD` and `db-password` are two each.
pub fn words(r: Reader) -> Vec<Range<usize>> {
    let is_letter = |b: u8| b.is_ascii_alphabetic() || b >= 0x80;
    let mut words = Vec::with_capacity(r.bytes.len() / 6);
    let mut at = 0;
    while at < r.bytes.len() {
        if !is_letter(r.bytes[at]) {
            at += 1;
            continue;
        }
        let mut end = at + 1;
        while is_letter(r.at(end)) && !begins_inside(r, end) {
            end += 1;
        }
        let start = if r.begins_written_out_break(at) {
            at + 1
        } else {
            at
        };
        if start < end {
            words.push(start..end);
        }
        at = end;
    }
    words
}

/// `Code` in `errorCode` and in `HTTPCode`.
fn begins_inside(r: Reader, at: usize) -> bool {
    let after_capitals = r.before(at).is_ascii_uppercase() && r.at(at + 1).is_ascii_lowercase();
    r.at(at).is_ascii_uppercase() && (r.before(at).is_ascii_lowercase() || after_capitals)
}

/// The longest label that begins with the first of these words, and how many words it has.
pub fn label(r: Reader, words: &[Range<usize>]) -> Option<(Label, usize)> {
    // No label begins with a shorter or longer word.
    if !(1..=36).contains(&words[0].len()) {
        return None;
    }
    let lower = |word: &Range<usize>| r.part(word.start, word.end).to_lowercase();
    let known = BY_WORD.get(lower(&words[0]).as_str())?;
    let fits = |more: &Vec<&str>| {
        let mut end = words[0].end;
        more.len() < words.len()
            && more.iter().zip(&words[1..]).all(|(name, word)| {
                let near = word.start - end <= 2 && !r.bytes[end..word.start].contains(&b'\n');
                end = word.end;
                near && lower(word) == *name
            })
    };
    known
        .iter()
        .find(|(more, _)| fits(more))
        .map(|(more, label)| (*label, more.len() + 1))
}
