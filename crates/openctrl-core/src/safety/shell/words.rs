//! Takes a line apart into its commands, also those that stand inside others.

mod others;

/// So deep one can stand in another. Whoever goes deeper hides something.
const DEEPEST: usize = 6;

/// How far this looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    /// What a line does that needs an order.
    Here,
    /// Also what it does on another computer, in a container or through a program that runs others, and which files it writes to.
    Everywhere,
}

/// One command of a line.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Line {
    pub words: Vec<String>,
    /// The files that its output goes to.
    pub into: Vec<Output>,
    /// The text that it reads, if that stands in the line.
    pub told: Option<String>,
    /// It runs on another computer or in a container.
    pub is_far: bool,
    /// The values that are set before it: "A=1".
    pub sets: Vec<String>,
    /// Commands with the same number give their output to each other.
    pub pipe: usize,
}

/// The output becomes a part of the line around it, as with `$( )`.
pub(super) const INTO_THE_LINE: usize = usize::MAX;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Output {
    pub file: String,
    /// It goes behind what is there already.
    pub adds: bool,
}

/// Every command in the text as its words, without quotes and without what only stands before it, such as "sudo".
pub(super) fn commands(text: &str) -> Vec<Vec<String>> {
    let found = taken_apart(text, Reach::Here);
    found.into_iter().map(|line| line.words).collect()
}

/// The same, also those that only run somewhere else, with the files that they write to.
pub(super) fn everywhere(text: &str) -> Vec<Line> {
    taken_apart(text, Reach::Everywhere)
}

fn taken_apart(text: &str, reach: Reach) -> Vec<Line> {
    let mut found = Vec::new();
    take_apart(text, (reach, false), DEEPEST, &mut found);
    found
}

/// The program without its folder and its ending, in small letters.
pub(super) fn name_of(command: &[String]) -> String {
    let Some(first) = command.first() else {
        return String::new();
    };
    let name = first
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(first)
        .to_lowercase();
    let short = [".exe", ".cmd", ".bat"]
        .iter()
        .find_map(|end| name.strip_suffix(end));
    short.map_or(name.clone(), Into::into)
}

fn take_apart(text: &str, (reach, is_far): (Reach, bool), depth: usize, found: &mut Vec<Line>) {
    if depth == 0 {
        return;
    }
    let (simple, inner) = split(text, reach);
    for line in simple {
        unwrap(Line { is_far, ..line }, reach, depth, found);
    }
    let begin = found.len();
    for text in inner {
        take_apart(&text, (reach, is_far), depth - 1, found);
    }
    for line in &mut found[begin..] {
        line.pipe = INTO_THE_LINE;
    }
}

/// The commands of a line, and the texts of those in `$( )` and between backticks.
fn split(text: &str, reach: Reach) -> (Vec<Line>, Vec<String>) {
    let letters: Vec<char> = text.chars().collect();
    let (mut taking, mut inner) = (Taking::default(), Vec::new());
    let mut quote = None;
    let mut at = 0;
    while let Some(&c) = letters.get(at) {
        let next = letters.get(at + 1).copied();
        at += 1;
        if quote == Some('\'') {
            match c {
                '\'' => quote = None,
                _ => taking.letter(c),
            }
            continue;
        }
        let is_told = reach == Reach::Everywhere && quote.is_none() && matches!(c, '<' | '>');
        if (c == '$' || is_told) && next == Some('(') || c == '`' {
            let begin = if c == '`' { at } else { at + 1 };
            let end = end_of(&letters, begin, c == '`');
            inner.push(letters[begin..end].iter().collect());
            // It is a part of the word, but nobody knows which.
            taking.letter('$');
            at = (end + 1).min(letters.len());
            continue;
        }
        if c == '\\' {
            // Between the folders of Windows it is only a sign. "\rm" is "rm".
            match next {
                Some(it) if it.is_whitespace() || "\"'`$\\;&|()".contains(it) => {
                    taking.letter(it);
                    at += 1;
                }
                Some(it) if it.is_alphabetic() && taking.word.is_none() => {}
                _ => taking.letter(c),
            }
            continue;
        }
        if quote == Some('"') {
            match c {
                '"' => quote = None,
                _ => taking.letter(c),
            }
            continue;
        }
        let before = at.checked_sub(2).map(|at| letters[at]);
        let after_arrow = before == Some('>');
        match c {
            // Also inside of a word, as in "don't". Then nothing closes it, and the rest is one word.
            '\'' | '"' => {
                let is_closed = letters[at..].contains(&c);
                match is_closed {
                    true => {
                        quote = Some(c);
                        taking.word.get_or_insert_default();
                    }
                    false => taking.letter(c),
                }
            }
            '^' if next.is_some_and(char::is_alphabetic) => {}
            '&' if after_arrow || next == Some('>') => taking.letter(c),
            '<' | '>' | '{' | '}' if reach == Reach::Everywhere => {
                at += taking.sign(c, &letters[at..]);
            }
            '\n' | '\r' | ';' | '&' | '|' | '(' | ')' => {
                taking.ends_line();
                let is_pipe = match c {
                    '|' => next != Some('|') && before != Some('|'),
                    '&' => before == Some('|'),
                    _ => matches!(c, '(' | ')'),
                };
                taking.pipe += usize::from(!is_pipe);
                if c == '\n' {
                    at += taking.text_below(&letters[at..]);
                }
            }
            _ if c.is_whitespace() => taking.ends_word(),
            _ => taking.letter(c),
        }
    }
    taking.ends_line();
    let mut lines = taking.lines;
    lines.retain(|it| !it.into.is_empty() || it.words.iter().any(|word| !word.is_empty()));
    (lines, inner)
}

/// What the next word is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Next {
    #[default]
    Word,
    /// A file that is written anew.
    Into,
    /// A file that gets more behind what it has.
    Onto,
    /// The sign that ends a text below this line.
    End,
    /// The text that the command reads.
    Told,
    /// A file that it reads, or one for its errors.
    Aside,
}

/// The commands of a line so far.
#[derive(Default)]
struct Taking {
    lines: Vec<Line>,
    line: Line,
    /// The number of the commands that give their output to each other.
    pipe: usize,
    word: Option<String>,
    next: Next,
    /// The sign that ends a text below, and the command that reads it.
    below: Option<(String, usize)>,
}

impl Taking {
    fn letter(&mut self, c: char) {
        self.word.get_or_insert_default().push(c);
    }

    fn ends_word(&mut self) {
        let Some(word) = self.word.take() else {
            return;
        };
        let mut goes = |adds| {
            let file = word.clone();
            self.line.into.push(Output { file, adds });
        };
        match std::mem::take(&mut self.next) {
            Next::Word => self.line.words.push(word),
            Next::Into => goes(false),
            Next::Onto => goes(true),
            Next::End => self.below = Some((word, self.lines.len())),
            Next::Told => self.line.told = Some(word),
            Next::Aside => {}
        }
    }

    fn ends_line(&mut self) {
        self.ends_word();
        self.next = Next::Word;
        let line = std::mem::take(&mut self.line);
        let pipe = self.pipe;
        self.lines.push(Line { pipe, ..line });
    }

    /// An arrow or a bracket, with what comes behind it. Gives back how many letters of that belong to it.
    fn sign(&mut self, c: char, rest: &[char]) -> usize {
        let at = |place: usize| rest.get(place).copied();
        let word = self.word.as_deref().unwrap_or_default();
        match c {
            // "{}" stands for a file, and "${HOME}" for a folder. Otherwise commands stand between them.
            '{' if at(0) != Some('}') && matches!(word, "" | "%" | "?") => self.ends_line(),
            '}' if !word.contains('{') => self.ends_line(),
            '{' | '}' => self.letter(c),
            // "a -> b" and "a => b"
            '>' if word.ends_with(['-', '=']) => self.letter(c),
            '<' => {
                self.ends_word();
                let more = rest.iter().take_while(|it| **it == '<').count();
                self.next = [Next::Aside, Next::End, Next::Told][more.min(2)];
                let is_indented = more == 1 && matches!(at(1), Some('-' | '~'));
                return more + usize::from(is_indented);
            }
            _ => return self.arrow(rest),
        }
        0
    }

    /// `> file`, `>> file`, `2>&1` and the like.
    fn arrow(&mut self, rest: &[char]) -> usize {
        let word = self.word.take().unwrap_or_default();
        let is_number = !word.is_empty() && word.bytes().all(|it| it.is_ascii_digit());
        let before = word.strip_suffix(['&', '*']).unwrap_or(&word);
        if !is_number && !before.is_empty() {
            self.word = Some(before.into());
            self.ends_word();
        }
        let adds = rest.first() == Some(&'>');
        let mut taken = usize::from(adds || rest.first() == Some(&'|'));
        if rest.get(taken) == Some(&'&') {
            taken += 1;
            let is_stream = |it: &&char| it.is_ascii_digit() || **it == '-';
            let streams = rest[taken..].iter().take_while(is_stream).count();
            if streams > 0 {
                return taken + streams;
            }
        }
        self.next = match () {
            () if is_number && word != "1" => Next::Aside,
            () if adds => Next::Onto,
            () => Next::Into,
        };
        taken
    }

    /// The text from `<<END` to `END`, which is no command of this line. Gives back its length.
    fn text_below(&mut self, rest: &[char]) -> usize {
        let Some((end, reads)) = self.below.take() else {
            return 0;
        };
        let text: String = rest.iter().collect();
        let mut length = 0;
        let mut told = String::new();
        for line in text.split_inclusive('\n') {
            length += line.chars().count();
            if line.trim() == end {
                break;
            }
            told += line;
        }
        if let Some(line) = self.lines.get_mut(reads) {
            line.told = Some(told);
        }
        length
    }
}

fn end_of(letters: &[char], begin: usize, is_tick: bool) -> usize {
    let mut open = 1;
    for (at, c) in letters.iter().enumerate().skip(begin) {
        match c {
            '`' if is_tick => return at,
            '(' if !is_tick => open += 1,
            ')' if !is_tick => open -= 1,
            _ => {}
        }
        if open == 0 {
            return at;
        }
    }
    letters.len()
}

/// Takes off what stands before the program, and looks into what another one is told to run.
fn unwrap(mut line: Line, reach: Reach, depth: usize, found: &mut Vec<Line>) {
    let is_everywhere = reach == Reach::Everywhere;
    let sets = leave_out_what_starts_it(&mut line.words, is_everywhere);
    if is_everywhere {
        line.sets = sets;
    }
    let words = &line.words;
    let name = name_of(words);
    if words.is_empty() && line.into.is_empty() && line.sets.is_empty() {
        return;
    }
    let begin = found.len();
    let small: Vec<_> = words.iter().map(|it| it.to_lowercase()).collect();
    let after = |is_it: &dyn Fn(&str) -> bool| {
        small
            .iter()
            .position(|it| is_it(it))
            .map(|at| words[at + 1..].to_vec())
    };
    let told = match name.as_str() {
        "sh" | "bash" | "zsh" | "dash" | "fish" | "ksh" | "su" => {
            let order =
                after(&|it| it.starts_with('-') && !it.starts_with("--") && it.contains('c'));
            order.and_then(|rest| rest.first().cloned())
        }
        "cmd" => after(&|it| matches!(it, "/c" | "/k" | "/r")).map(|rest| rest.join(" ")),
        "powershell" | "pwsh" => {
            after(&|it| matches!(it, "-c" | "-command")).map(|rest| rest.join(" "))
        }
        "eval" | "iex" | "invoke-expression" => Some(words[1..].join(" ")),
        "wsl" => {
            let rest = words[1..].iter().skip_while(|it| it.starts_with('-'));
            Some(rest.cloned().collect::<Vec<_>>().join(" "))
        }
        "find" => {
            let order = after(&|it| matches!(it, "-exec" | "-execdir" | "-ok" | "-okdir"));
            if let Some(words) = order {
                let is_far = line.is_far;
                let order = Line {
                    words,
                    is_far,
                    ..Line::default()
                };
                unwrap(order, reach, depth, found);
            }
            None
        }
        _ => None,
    };
    if let Some(told) = told.filter(|told| !told.trim().is_empty()) {
        take_apart(&told, (reach, line.is_far), depth - 1, found);
    }
    if is_everywhere && depth > 1 {
        let is_far = line.is_far || others::is_far(&name);
        for order in others::told(&name, &line) {
            match order {
                others::Order::Text(text) => {
                    take_apart(&text, (reach, is_far), depth - 1, found);
                }
                others::Order::Words(words) => {
                    let order = Line {
                        words,
                        is_far,
                        ..Line::default()
                    };
                    unwrap(order, reach, depth - 1, found);
                }
            }
        }
    }
    for inner in &mut found[begin..] {
        inner.pipe = line.pipe;
    }
    found.push(line);
}

/// Takes away what only starts another command: `sudo -u kim`, `env A=1`, `caffeinate -d`. Gives back the values that it sets.
fn leave_out_what_starts_it(words: &mut Vec<String>, is_everywhere: bool) -> Vec<String> {
    const BEFORE: [&str; 26] = [
        "sudo",
        "doas",
        "env",
        "command",
        "builtin",
        "exec",
        "nohup",
        "time",
        "nice",
        "caffeinate",
        "stdbuf",
        "then",
        "do",
        "else",
        "elif",
        "if",
        "while",
        "until",
        "!",
        "{",
        "call",
        "start",
        "winpty",
        "timeout",
        "xargs",
        "parallel",
    ];
    /// Switches of these programs that have a value behind them.
    const WITH_VALUE: [&str; 14] = [
        "-u", "-g", "-h", "-p", "-C", "-T", "-n", "-I", "-L", "-P", "-d", "-s", "-E", "--user",
    ];
    let mut sets = Vec::new();
    while let Some(first) = words.first() {
        let is_setting = first.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        let name = name_of(words);
        if is_setting || first.is_empty() {
            let set = words.remove(0);
            sets.extend(is_setting.then_some(set));
            continue;
        }
        let starts_one = BEFORE.contains(&name.as_str())
            || is_everywhere && others::ALSO_BEFORE.contains(&name.as_str());
        if !starts_one {
            break;
        }
        let is_switch =
            |it: &String| it.starts_with('-') || it.bytes().all(|it| it.is_ascii_digit());
        if name == "caffeinate" && words[1..].iter().all(is_switch) {
            break;
        }
        words.remove(0);
        let has_value = |switch: &str| match name.as_str() {
            // Its "-d" stands alone, and keeps the screen on.
            "caffeinate" => matches!(switch, "-t" | "-w"),
            _ => WITH_VALUE.contains(&switch),
        };
        while let Some(switch) = words.first().filter(|it| it.starts_with('-')).cloned() {
            words.remove(0);
            if has_value(&switch) && words.len() > 1 {
                words.remove(0);
            }
        }
        if name == "timeout" && words.len() > 1 {
            words.remove(0);
        }
    }
    sets
}
