//! Words that an AI writes by mistake: the marks of a tool call, or the name of a value that it wanted to fill in later. Nobody
//! wants to read or hear them, so they are no answer.

/// Whether the words hold such marks, or are nothing but such a name.
pub fn is_leftover(words: &str) -> bool {
    const MARKS: [&str; 8] = [
        "<invoke",
        "</invoke",
        "<parameter",
        "</parameter",
        "<function_call",
        "</function_call",
        "<tool_call",
        "</tool_call",
    ];
    let words = words.trim().to_lowercase();
    let is_one_word = !words.contains(char::is_whitespace);
    let name = words.trim_matches(|letter: char| !letter.is_alphanumeric());
    MARKS.iter().any(|mark| words.contains(mark)) || (is_one_word && name.ends_with("placeholder"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_and_names_of_values_are_no_answer() {
        for words in [
            "_placeholder",
            "<placeholder>",
            "open-folder-placeholder",
            "Done.</parameter>\n</invoke>",
            "<parameter name=\"n\">1</parameter>",
            "<tool_call>look",
        ] {
            assert!(is_leftover(words), "{words}");
        }
    }

    #[test]
    fn whoever_asks_about_such_things_gets_their_answer() {
        for words in [
            "",
            "The page is open.",
            "A placeholder is a text that stands in a field until you type.",
            "A list begins with <ul> and ends with </ul>.",
            "x < parameter",
        ] {
            assert!(!is_leftover(words), "{words}");
        }
    }
}
