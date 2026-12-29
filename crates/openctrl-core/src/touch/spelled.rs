//! A word that the person says letter by letter: "S A R A", "S-A-R-A".

/// So many letters in a row are one word. "Plan A" and "A B testing" have fewer.
const FEWEST: usize = 3;

/// The words with such letters as one word. Nothing if there are none.
pub(super) fn joined(text: &str) -> Option<String> {
    let words: Vec<_> = text.split_whitespace().collect();
    let mut all = Vec::new();
    let mut rest = &words[..];
    let mut has_joined = false;
    while let [first, others @ ..] = rest {
        let run = rest.iter().map_while(|word| letters(word));
        let run: Vec<_> = run.collect();
        match one_word(&run.concat()) {
            Some(word) => {
                has_joined = true;
                all.push(word);
                rest = &rest[run.len()..];
            }
            None => {
                all.push((*first).into());
                rest = others;
            }
        }
    }
    has_joined.then(|| all.join(" "))
}

/// Of "S", "S," or "S-A-R-A".
fn letters(word: &str) -> Option<Vec<char>> {
    let parts = word.trim_end_matches([',', '.']).split('-');
    let letter = |part: &str| {
        let mut letters = part.chars();
        let only = letters.next().filter(|_| letters.next().is_none())?;
        only.is_alphanumeric().then_some(only)
    };
    parts.map(letter).collect()
}

/// As a name is written. With a number in it, it is a code.
fn one_word(letters: &[char]) -> Option<String> {
    let count = letters.iter().filter(|it| it.is_alphabetic()).count();
    if count < FEWEST {
        return None;
    }
    let word: String = letters.iter().collect();
    if count < letters.len() {
        return Some(word.to_uppercase());
    }
    Some(super::edit::large(&word.to_lowercase()))
}
