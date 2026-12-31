//! Takes a line apart into its commands, also those that stand inside others.

/// So deep one can stand in another. Whoever goes deeper hides something.
const DEEPEST: usize = 6;

/// Every command in the text as its words, without quotes and without what only stands before it, such as "sudo".
pub(super) fn commands(text: &str) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    take_apart(text, DEEPEST, &mut found);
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

fn take_apart(text: &str, depth: usize, found: &mut Vec<Vec<String>>) {
    if depth == 0 {
        return;
    }
    let (simple, inner) = split(text);
    for command in simple {
        unwrap(command, depth, found);
    }
    for text in inner {
        take_apart(&text, depth - 1, found);
    }
}

/// The commands of a line, and the texts of those in `$( )` and between backticks.
fn split(text: &str) -> (Vec<Vec<String>>, Vec<String>) {
    let letters: Vec<char> = text.chars().collect();
    let (mut commands, mut inner) = (Vec::new(), Vec::new());
    let (mut words, mut word) = (Vec::new(), None::<String>);
    let mut quote = None;
    let mut at = 0;
    while let Some(&c) = letters.get(at) {
        let next = letters.get(at + 1).copied();
        at += 1;
        if quote == Some('\'') {
            match c {
                '\'' => quote = None,
                _ => word.get_or_insert_default().push(c),
            }
            continue;
        }
        if c == '$' && next == Some('(') || c == '`' {
            let begin = if c == '`' { at } else { at + 1 };
            let end = end_of(&letters, begin, c == '`');
            inner.push(letters[begin..end].iter().collect());
            // It is a part of the word, but nobody knows which.
            word.get_or_insert_default().push('$');
            at = (end + 1).min(letters.len());
            continue;
        }
        if c == '\\' {
            // Between the folders of Windows it is only a sign. "\rm" is "rm".
            match next {
                Some(it) if it.is_whitespace() || "\"'`$\\;&|()".contains(it) => {
                    word.get_or_insert_default().push(it);
                    at += 1;
                }
                Some(it) if it.is_alphabetic() && word.is_none() => {}
                _ => word.get_or_insert_default().push(c),
            }
            continue;
        }
        if quote == Some('"') {
            match c {
                '"' => quote = None,
                _ => word.get_or_insert_default().push(c),
            }
            continue;
        }
        let after_arrow = at >= 2 && letters[at - 2] == '>';
        match c {
            // Also inside of a word, as in "don't". Then nothing closes it, and the rest is one word.
            '\'' | '"' => {
                let is_closed = letters[at..].contains(&c);
                match is_closed {
                    true => {
                        quote = Some(c);
                        word.get_or_insert_default();
                    }
                    false => word.get_or_insert_default().push(c),
                }
            }
            '^' if next.is_some_and(char::is_alphabetic) => {}
            '&' if after_arrow || next == Some('>') => word.get_or_insert_default().push(c),
            '\n' | '\r' | ';' | '&' | '|' | '(' | ')' => {
                words.extend(word.take());
                commands.push(std::mem::take(&mut words));
            }
            _ if c.is_whitespace() => words.extend(word.take()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    commands.push(words);
    commands.retain(|words| words.iter().any(|word| !word.is_empty()));
    (commands, inner)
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
fn unwrap(mut words: Vec<String>, depth: usize, found: &mut Vec<Vec<String>>) {
    leave_out_what_starts_it(&mut words);
    let name = name_of(&words);
    if words.is_empty() {
        return;
    }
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
            if let Some(order) = order {
                unwrap(order, depth, found);
            }
            None
        }
        _ => None,
    };
    if let Some(told) = told.filter(|told| !told.trim().is_empty()) {
        take_apart(&told, depth - 1, found);
    }
    found.push(words);
}

/// Takes away what only starts another command: `sudo -u kim`, `env A=1`, `caffeinate -d`.
fn leave_out_what_starts_it(words: &mut Vec<String>) {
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
    while let Some(first) = words.first() {
        let is_setting = first.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        let name = name_of(words);
        if is_setting || first.is_empty() {
            words.remove(0);
            continue;
        }
        if !BEFORE.contains(&name.as_str()) {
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
}
