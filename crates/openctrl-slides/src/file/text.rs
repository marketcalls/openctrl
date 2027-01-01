//! Texts with their languages, fonts and sizes. What a text has in common with its place in the layout is not said again, so that it
//! changes with the layout.

use super::xml::{emu, ink, points, safe};
use crate::place::{Table, Words};
use crate::role::{Ink, Role};
use crate::script::Slot;
use crate::writing::{Run, Writing, line_of_font};
use openctrl_core::slides::look::{DASH, Letters, TEXT_FONT};

/// Writes the texts of one presentation.
pub struct Pen<'a> {
    pub writing: &'a Writing,
}

/// What the place of a text already says.
struct Usual {
    letters: Letters,
    between: f32,
    /// See [`line`].
    line: i64,
    from_the_right: bool,
}

/// How one text looks.
struct Tone {
    role: Role,
    letters: Letters,
    between: f32,
    /// Only where the place does not say it.
    ink: Option<Ink>,
    is_bold: bool,
}

impl Pen<'_> {
    /// How the texts of a place look, for a layout. A point can have points below it, which begin further right.
    pub fn style(&self, role: Role, level: usize) -> String {
        let usual = self.usual(role);
        let face = role.face();
        let (indent, font) = (
            emu(role.indent()),
            if face.is_of_titles { "mj" } else { "mn" },
        );
        let dash = if indent > 0 {
            format!(
                r#"<a:buClr><a:schemeClr val="accent1"/></a:buClr><a:buFont typeface="{TEXT_FONT}"/><a:buChar char="{DASH}"/>"#
            )
        } else {
            "<a:buNone/>".to_owned()
        };
        // The number of the slide stands at the other end.
        let is_at_right = usual.from_the_right != (role == Role::SlideNumber);
        format!(
            r#"<a:lvl{level}pPr marL="{left}" indent="{back}" algn="{side}" defTabSz="914400" rtl="{rtl}" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">{line}{between}{dash}<a:defRPr sz="{size}" b="{bold}" kern="1200" spc="{spacing}">{ink}<a:latin typeface="+{font}-lt"/><a:ea typeface="+{font}-ea"/><a:cs typeface="+{font}-cs"/></a:defRPr></a:lvl{level}pPr>"#,
            left = indent * level as i64,
            back = -indent,
            side = side(is_at_right),
            rtl = u8::from(usual.from_the_right),
            line = line_xml(usual.line),
            between = between_xml(usual.between),
            size = points(usual.letters.size),
            bold = u8::from(face.is_bold),
            spacing = spacing(&usual.letters),
            ink = ink(role.ink()),
        )
    }

    /// Of the page for the notes, which is no slide and has nothing of their look.
    pub fn style_of_notes(&self, level: usize) -> String {
        let left = 342_900 * (level - 1);
        let ink = ink(Ink::Text);
        format!(
            r#"<a:lvl{level}pPr marL="{left}" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1"><a:defRPr sz="1200" kern="1200">{ink}<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl{level}pPr>"#
        )
    }

    fn usual(&self, role: Role) -> Usual {
        let stands_higher = self.writing.stands_higher;
        let (letters, between) = role.letters(stands_higher, 0);
        let of_look = role.face().line();
        let of_font = if stands_higher {
            self.writing.line.max(of_look)
        } else {
            of_look
        };
        Usual {
            letters,
            between,
            line: line(role, &letters, of_font),
            from_the_right: self.writing.is_from_the_right,
        }
    }

    pub fn paragraphs(&self, words: &Words) -> String {
        let tone = Tone {
            role: words.role,
            letters: words.letters,
            between: words.between,
            ink: None,
            is_bold: false,
        };
        let usual = self.usual(words.role);
        let paragraphs = words.paragraphs.iter();
        paragraphs
            .map(|text| self.paragraph(text, &tone, Some(&usual)))
            .collect()
    }

    /// One text in a table. No layout says anything about it.
    pub fn cell(&self, text: &str, role: Role, table: &Table) -> String {
        let tone = Tone {
            role,
            letters: table.letters,
            between: 0.0,
            ink: Some(role.ink()),
            is_bold: role.face().is_bold,
        };
        self.paragraph(text, &tone, None)
    }

    fn paragraph(&self, text: &str, tone: &Tone, usual: Option<&Usual>) -> String {
        let of_font = line_of_font(text, tone.role.face().line());
        let line = line(tone.role, &tone.letters, of_font);
        let from_the_right = self.writing.is_text_from_the_right(text);
        let mut about = String::new();
        if usual.is_none_or(|it| it.from_the_right != from_the_right) {
            let (side, rtl) = (side(from_the_right), u8::from(from_the_right));
            about = format!(r#" algn="{side}" rtl="{rtl}""#);
        }
        let mut inside = String::new();
        if usual.is_none_or(|it| it.line != line) {
            inside += &line_xml(line);
        }
        if usual.is_none_or(|it| points(it.between) != points(tone.between)) {
            inside += &between_xml(tone.between);
        }
        let properties = match (about.is_empty(), inside.is_empty()) {
            (true, true) => String::new(),
            (_, true) => format!("<a:pPr{about}/>"),
            _ => format!("<a:pPr{about}>{inside}</a:pPr>"),
        };
        let runs = self.runs(text, |tag, run| tone.tag(tag, run, usual));
        format!("<a:p>{properties}{runs}</a:p>")
    }

    /// What the one who speaks reads. Every line is a paragraph, and the notes page says how it looks.
    pub fn notes(&self, text: &str) -> String {
        let paragraph = |line: &str| {
            let from_the_right = self.writing.is_text_from_the_right(line);
            let properties = if from_the_right {
                r#"<a:pPr algn="r" rtl="1"/>"#
            } else {
                ""
            };
            let runs = self.runs(line, |tag, run| tag_of(tag, run, "", ""));
            format!("<a:p>{properties}{runs}</a:p>")
        };
        text.split('\n').map(paragraph).collect()
    }

    /// `tag_for` gives the properties of a run under this name of the tag.
    fn runs(&self, text: &str, tag_for: impl Fn(&str, &Run) -> String) -> String {
        let runs = self.writing.runs(text);
        let Some(last) = runs.last() else {
            let nothing = Run {
                text: "",
                language: self.writing.language(),
                font: None,
                stands_higher: false,
            };
            return tag_for("a:endParaRPr", &nothing);
        };
        let mut xml = String::new();
        for run in &runs {
            let properties = tag_for("a:rPr", run);
            for (nth, line) in run.text.split('\n').enumerate() {
                if nth > 0 {
                    xml += &format!("<a:br>{properties}</a:br>");
                }
                if !line.is_empty() {
                    xml += &format!("<a:r>{properties}<a:t>{}</a:t></a:r>", safe(line));
                }
            }
        }
        // What somebody writes behind it looks the same.
        xml + &tag_for("a:endParaRPr", last)
    }
}

impl Tone {
    fn tag(&self, tag: &str, run: &Run, usual: Option<&Usual>) -> String {
        let mut about = String::new();
        let size = points(self.letters.size);
        if usual.is_none_or(|it| points(it.letters.size) != size) {
            about += &format!(r#" sz="{size}""#);
        }
        if self.is_bold {
            about += r#" b="1""#;
        }
        let spacing = if run.stands_higher {
            0
        } else {
            spacing(&self.letters)
        };
        if spacing != usual.map_or(0, |it| self::spacing(&it.letters)) {
            about += &format!(r#" spc="{spacing}""#);
        }
        tag_of(tag, run, &about, self.ink.map(ink).unwrap_or_default())
    }
}

fn tag_of(tag: &str, run: &Run, about: &str, ink: &str) -> String {
    let font = run.font.map(|(slot, font)| {
        let slot = match slot {
            Slot::Latin => "latin",
            Slot::EastAsian => "ea",
            Slot::Complex => "cs",
        };
        format!(r#"<a:{slot} typeface="{font}"/>"#)
    });
    let inside = format!("{ink}{}", font.unwrap_or_default());
    let language = run.language;
    if inside.is_empty() {
        format!(r#"<{tag} lang="{language}"{about} dirty="0"/>"#)
    } else {
        format!(r#"<{tag} lang="{language}"{about} dirty="0">{inside}</{tag}>"#)
    }
}

fn side(is_right: bool) -> &'static str {
    if is_right { "r" } else { "l" }
}

/// The height of a line in thousandths of a percent of what the font has by itself. With a fixed height, letters that somebody makes
/// larger in the app would stand over each other.
fn line(role: Role, letters: &Letters, line_of_font: f32) -> i64 {
    // It has only one, and its place is counted from the ground. Each app divides a smaller height in its own way.
    if role == Role::Number {
        return 100_000;
    }
    let share = letters.line / letters.size / line_of_font;
    (f64::from(share) * 1000.0).round() as i64 * 100
}

fn line_xml(line: i64) -> String {
    format!(r#"<a:lnSpc><a:spcPct val="{line}"/></a:lnSpc>"#)
}

fn between_xml(between: f32) -> String {
    format!(
        r#"<a:spcBef><a:spcPts val="{}"/></a:spcBef>"#,
        points(between)
    )
}

/// Between letters, in hundredths of a point.
fn spacing(letters: &Letters) -> i64 {
    points(letters.size * letters.spacing)
}
