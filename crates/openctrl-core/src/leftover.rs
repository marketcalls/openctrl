//! Words that an AI writes by mistake: the marks of a tool call, a piece of one, or the name of a value that it wanted to fill in
//! later. Nobody wants to read or hear them, so they are no answer. Neither is a row of empty lines.

use crate::spoken::plain_words;

/// Whether the words hold such marks, or are nothing but such pieces.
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
    let small = words.trim().to_lowercase();
    // Whoever explains such a mark puts it between these signs.
    let holds = |mark: &&str| {
        let mut places = small.match_indices(*mark);
        places.any(|(at, _)| !small[..at].ends_with('`'))
    };
    MARKS.iter().any(holds) || is_only_pieces(words.trim()) || is_empty_lines(&small)
}

/// Whether nothing stands there but tags of a call and names of values: `<do_steps></do_steps>` or "_placeholder _placeholder".
/// Every other tag, such as `<title></title>`, can be the answer to a question about it.
fn is_only_pieces(words: &str) -> bool {
    let mut rest = words;
    while let Some(next) = without_first_piece(rest) {
        rest = next.trim_start();
    }
    rest.is_empty() && !words.is_empty()
}

/// What stands behind the first piece. Nothing if the words do not begin with one.
fn without_first_piece(words: &str) -> Option<&str> {
    let Some(tag) = words.strip_prefix('<') else {
        let end = words
            .find([' ', '\n', '\t', '\r', '<'])
            .unwrap_or(words.len());
        let (word, rest) = words.split_at(end);
        return is_name_of_a_value(word).then_some(rest);
    };
    // The last one often breaks off.
    let end = tag.find(['>', '<', '\n']).unwrap_or(tag.len());
    let (name, rest) = tag.split_at(end);
    let rest = rest.strip_prefix('>').unwrap_or(rest);
    (is_part_of_a_call(name) || is_name_of_a_value(name)).then_some(rest)
}

/// "_placeholder" and "open-folder-placeholder". "Placeholder" can be what somebody wanted to know.
fn is_name_of_a_value(word: &str) -> bool {
    let name = word.trim_matches(|letter: char| !letter.is_alphanumeric());
    let is_word = word == name && word.starts_with(char::is_uppercase);
    name.to_lowercase().ends_with("placeholder") && !is_word
}

fn is_part_of_a_call(tag: &str) -> bool {
    const PARTS: [&str; 7] = [
        "invoke",
        "steps",
        "tool",
        "function",
        "parameter",
        "parameters",
        "arguments",
    ];
    let name = tag.trim_matches(['/', ' ']);
    let name = name
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_lowercase();
    name.split(['_', '-', ':'])
        .any(|part| PARTS.contains(&part))
}

/// A single "<br>" can be the answer to a question about web pages.
fn is_empty_lines(words: &str) -> bool {
    let marks = words.matches("<br").count();
    let forms = ["<br />", "<br/>", "<br>"];
    let rest = forms
        .iter()
        .fold(words.to_owned(), |rest, mark| rest.replace(mark, ""));
    marks > 1 && rest.trim().is_empty()
}

/// "check check": the name of something to do, twice and nothing else. A weak AI writes it instead of the step. "Bye bye" can be the
/// answer to a question, and so can these words if they stand in the `request`.
pub(crate) fn only_names_a_step(request: &str, words: &str) -> bool {
    const NAMES: &str = "check press click type key look see read scroll open wait watch say ask done step steps call invoke tool";
    let words = plain_words(words);
    let [first, second] = &words[..] else {
        return false;
    };
    let asked = plain_words(request);
    first == second
        && NAMES.split(' ').any(|name| name == first)
        && !asked.windows(2).any(|two| two == words)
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
            "<br>\n\n\n<br>\n\n\n<br>",
            "<br/> <br />",
        ] {
            assert!(is_leftover(words), "{words}");
        }
    }

    /// Nothing but the beginning of a call: an empty tag, two such words in a row, or the name of a value as a tag.
    #[test]
    fn a_broken_piece_of_a_call_is_no_answer() {
        for words in [
            "<do_steps></do_steps>",
            "<steps>\n</steps>\n\n\n<steps>\n</steps>",
            "<steps/>",
            "<tool-call-placeholder",
            "<next_step_placeholder>\n</next_step_placeholder>",
            "_placeholder\n\n_placeholder",
            "placeholder placeholder",
            "placeholder",
            "<steps> placeholder </steps>",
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
            "<br>",
            "One line<br>and<br>two more",
            "Placeholder",
            "It is called a placeholder.",
            "<title></title>",
            "<first_name></first_name>",
            "<steps>Boil the water</steps>",
            "In a list of tools, a call stands between `<tool_call>` and `</tool_call>`.",
        ] {
            assert!(!is_leftover(words), "{words}");
        }
    }

    #[test]
    fn a_step_named_twice_is_no_answer_unless_they_asked_for_these_words() {
        for words in ["check check", "check\n\ncheck", "press press", "Done done."] {
            assert!(only_names_a_step("switch on the light", words), "{words}");
        }
        assert!(!only_names_a_step(
            "say check check into the chat",
            "check check"
        ));
        for words in [
            "",
            "check",
            "bye bye",
            "Cha cha",
            "check it",
            "no no",
            "check check, and it is fine",
        ] {
            assert!(!only_names_a_step("which dance is that", words), "{words}");
        }
    }
}
