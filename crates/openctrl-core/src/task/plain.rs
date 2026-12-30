//! An AI likes to write stars around a number and backticks around a key. The bar shows plain text, so they would stand there.

const FENCE: &str = "```";

/// What it says to the person, without the marks. Code between two fences stays as it is, and so do stars that count, as in
/// "2**3" and "*.txt".
pub(super) fn plain(text: &str) -> String {
    let mut in_code = false;
    let mut lines = Vec::new();
    for line in text.split('\n') {
        if line.trim_start().starts_with(FENCE) {
            in_code = !in_code;
        } else if in_code {
            lines.push(line.to_owned());
        } else {
            let line = without_pairs(&begins(line), "**");
            lines.push(without_pairs(&line, "`"));
        }
    }
    lines.join("\n")
}

/// "## Result" is a heading, and "* milk" is one of a list.
fn begins(line: &str) -> String {
    let rest = line.trim_start();
    let before = &line[..line.len() - rest.len()];
    let title = rest.trim_start_matches('#');
    let is_title = (1..=6).contains(&(rest.len() - title.len())) && title.starts_with(' ');
    match rest.strip_prefix("* ") {
        _ if is_title => title.trim_start().into(),
        Some(item) => format!("{before}- {item}"),
        None => line.into(),
    }
}

/// Takes out each mark that has a second one behind it, with words in between that touch both.
fn without_pairs(line: &str, mark: &str) -> String {
    let own = |letter: char| mark.starts_with(letter);
    let mut plain = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find(mark) {
        let (before, from) = rest.split_at(at);
        let inside = &from[mark.len()..];
        let last = before.chars().last().or(plain.chars().last());
        let begins = !last.is_some_and(|it| it.is_alphanumeric() || own(it))
            && !inside.starts_with(|it: char| it.is_whitespace() || own(it));
        let end = inside.match_indices(mark).map(|(end, _)| end);
        let end = end.filter(|_| begins).find(|end| {
            let (words, after) = (&inside[..*end], &inside[end + mark.len()..]);
            !words.ends_with(char::is_whitespace) && !words.is_empty() && !after.starts_with(own)
        });
        plain.push_str(before);
        rest = match end {
            Some(end) => {
                plain.push_str(&inside[..end]);
                &inside[end + mark.len()..]
            }
            None => {
                plain.push_str(mark);
                inside
            }
        };
    }
    plain + rest
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn the_marks_are_gone_and_the_words_stay() {
        for (written, read) in [
            ("51 × 43 = **2193**", "51 × 43 = 2193"),
            ("**Total:** 12, **tax:** 3", "Total: 12, tax: 3"),
            ("The sum is (**2,193**).", "The sum is (2,193)."),
            ("பதில் **2193**ஆகும்", "பதில் 2193ஆகும்"),
            ("Press `main+s` or `F5`.", "Press main+s or F5."),
            (
                "## Result\nIt is 5.\n* milk\n  * eggs",
                "Result\nIt is 5.\n- milk\n  - eggs",
            ),
            (
                "Here it is:\n```\nlet a = `b` ** c;\n# note\n```\nDone.",
                "Here it is:\nlet a = `b` ** c;\n# note\nDone.",
            ),
        ] {
            assert_eq!(plain(written), read, "{written}");
        }
    }

    #[test]
    fn what_only_looks_like_a_mark_stays() {
        for text in [
            "2**3 is 8, and 2**3**2 is 512",
            "5 ** 3 ** 2",
            "It takes *args and **kwargs, or **a and **b",
            "all *.txt and *.rs files",
            "__init__.py",
            "Room #12, #3 in the list",
            "a ` b, it`s",
            "****",
            "**",
            "Two lines\n\nand a third\n",
            "",
        ] {
            assert_eq!(plain(text), text);
        }
    }
}
