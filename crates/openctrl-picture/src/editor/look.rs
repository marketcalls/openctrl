//! Changes how a mark looks. Nothing here gets outside of what makes sense, whatever somebody asks for.

use crate::draw::light;
use crate::mark::{Shadow, Style};
use openctrl_core::editor::{Amount, Color, Setting, ShadowSetting, Tool};
use std::ops::RangeInclusive;

/// A value that can become larger and smaller.
struct Scale {
    least: f32,
    most: f32,
    /// What one step adds, or for sizes by how much it multiplies.
    step: Step,
}

enum Step {
    Plus(f32),
    Times(f32),
}

const fn plus(limits: RangeInclusive<f32>, step: f32) -> Scale {
    Scale {
        least: *limits.start(),
        most: *limits.end(),
        step: Step::Plus(step),
    }
}

const fn times(limits: RangeInclusive<f32>, step: f32) -> Scale {
    Scale {
        least: *limits.start(),
        most: *limits.end(),
        step: Step::Times(step),
    }
}

const WIDTH: Scale = plus(1.0..=60.0, 2.0);
/// A marker is as high as a line of text, and an eraser as wide as what has to go.
const BROAD_WIDTH: Scale = plus(2.0..=200.0, 6.0);
const EDGE: Scale = plus(0.5..=40.0, 1.0);
const TIP: Scale = plus(1.0..=12.0, 1.0);
const LETTERS: Scale = times(6.0..=400.0, 1.2);
const SYMBOL: Scale = times(8.0..=1000.0, 1.2);
const CIRCLE: Scale = times(10.0..=300.0, 1.2);
const LINE_SPACE: Scale = plus(0.8..=3.0, 0.1);
const BIGGER: Scale = plus(1.1..=10.0, 0.5);
const PERCENT: Scale = plus(0.0..=100.0, 10.0);
const FROM_ONE: Scale = plus(1.0..=100.0, 10.0);
const ALIKE: Scale = plus(0.0..=100.0, 5.0);
const FALL: Scale = plus(0.0..=60.0, 2.0);

/// The smallest letters that openctrl makes by itself so that a text fits into the picture.
pub const SMALLEST_LETTERS: f32 = 6.0;
pub const BIGGEST_MARKER: f32 = 200.0;
pub const LEAST_BIGGER: f32 = 1.1;

impl Scale {
    fn changed(&self, now: f32, by: Amount) -> f32 {
        let new = match (by, &self.step) {
            (Amount::To(new), _) => new,
            (Amount::Steps(steps), Step::Plus(step)) => now + steps * step,
            (Amount::Steps(steps), Step::Times(step)) => now * step.powf(steps),
        };
        if new.is_nan() {
            return now;
        }
        // So that bigger and then smaller comes back to the same.
        let new = (new.clamp(self.least, self.most) * 100.0).round() / 100.0;
        new.clamp(self.least, self.most)
    }

    fn change(&self, value: &mut f32, by: Amount) {
        *value = self.changed(*value, by);
    }
}

/// A number that somebody changes, between two limits. `step` is what one step adds.
pub fn changed(now: f32, by: Amount, limits: RangeInclusive<f32>, step: f32) -> f32 {
    plus(limits, step).changed(now, by)
}

/// An order that was understood and leaves everything as it is.
pub const ALREADY: &str = "It is like that already, or it goes no further.";
/// The same for a size.
pub const NO_FURTHER: &str = "It goes no further than this.";

/// The size as one step more or less makes it. 1 is as it is now, and a number above 10 is meant in percent.
pub fn factor(by: Amount) -> f32 {
    const MOST: f32 = 20.0;
    let factor = match by {
        Amount::To(percent) if percent > 10.0 => percent / 100.0,
        Amount::To(factor) => factor,
        Amount::Steps(steps) => 1.2_f32.powf(steps),
    };
    if factor.is_nan() {
        1.0
    } else {
        factor.clamp(1.0 / MOST, MOST)
    }
}

/// Whether the design gives this setting to what the tool makes.
pub fn fits(tool: Tool, setting: &Setting) -> bool {
    use Tool::*;
    let has_words = matches!(tool, Text | Bubble);
    let is_line = matches!(tool, Arrow | Line);
    match setting {
        Setting::Color(_) | Setting::Lighter(_) | Setting::Stronger(_) => {
            tool.leaves_a_mark() || tool == Fill
        }
        Setting::Inside(_) => matches!(tool, Shape | Text | Bubble | Steps),
        Setting::Edge(_) | Setting::EdgeWidth(_) => {
            matches!(tool, Shape | Bubble | Text | Magnify)
        }
        Setting::Width(_) => {
            is_line || matches!(tool, Pen | Marker | Eraser | Shape | Bubble | Magnify)
        }
        Setting::Line(_) => is_line || matches!(tool, Shape | Bubble),
        Setting::Start(_)
        | Setting::End(_)
        | Setting::StartSize(_)
        | Setting::EndSize(_)
        | Setting::Curved(_) => is_line,
        // What is hidden has to stay hidden, so nothing can be seen through it.
        Setting::SeeThrough(_) => {
            (tool.leaves_a_mark() && !matches!(tool, Hide | Simplify))
                || matches!(tool, Fill | Eraser | Area)
        }
        Setting::Smooth(_) | Setting::SquareTip(_) => tool == Pen,
        Setting::FollowsText(_) => tool == Marker,
        Setting::Shadow(_) => {
            (tool.leaves_a_mark() && !matches!(tool, Hide | Simplify)) || tool == Area
        }
        Setting::Form(_) => matches!(tool, Shape | Area | Magnify | Steps),
        Setting::Bubble(_) | Setting::GrowsWithWords(_) => tool == Bubble,
        Setting::Symbol(_) => tool == Symbol,
        Setting::Words(_) | Setting::Underlined(_) | Setting::Align(_) | Setting::LineSpace(_) => {
            has_words
        }
        Setting::Font(_) | Setting::Bold(_) | Setting::Italic(_) => has_words || tool == Steps,
        Setting::Size(_) => has_words || matches!(tool, Symbol | Steps),
        Setting::NumberColor(_) => matches!(tool, Steps | Bubble),
        Setting::Count(_) | Setting::Number(_) => tool == Steps,
        Setting::Bigger(_) => tool == Magnify,
        Setting::Cover(_) | Setting::Strength(_) => tool == Hide,
        Setting::Alike(_) | Setting::Everywhere(_) => matches!(tool, SameColor | Fill),
        Setting::Behind(_) => matches!(tool, Area | SameColor | Eraser),
        Setting::SoftEdge(_) => tool == Eraser,
        Setting::ColorsFromPicture(_) | Setting::PicturesToo(_) => tool == Simplify,
    }
}

/// Changes what fits the tool. False if nothing of it does.
pub fn apply(style: &mut Style, tool: Tool, settings: &[Setting]) -> bool {
    let fitting = settings.iter().filter(|setting| fits(tool, setting));
    fitting.fold(false, |_, setting| {
        apply_one(style, tool, setting);
        true
    })
}

fn apply_one(style: &mut Style, tool: Tool, setting: &Setting) {
    match setting {
        Setting::Color(color) => recolor(style, tool, *color),
        Setting::Lighter(steps) => recolor(style, tool, lighter(main_color(style, tool), *steps)),
        Setting::Stronger(steps) => {
            recolor(style, tool, stronger(main_color(style, tool), *steps));
        }
        // A shape without any color could not be seen.
        Setting::Inside(None) if tool == Tool::Shape && style.edge.is_none() => {}
        Setting::Edge(None) if tool == Tool::Shape && style.inside.is_none() => {}
        Setting::Inside(inside) => {
            style.inside = *inside;
            if let (Tool::Steps, Some(inside)) = (tool, inside) {
                style.color = *inside;
            }
        }
        Setting::Edge(edge) => {
            style.edge = *edge;
            if let (Tool::Shape, Some(edge)) = (tool, edge) {
                style.color = *edge;
            }
        }
        Setting::EdgeWidth(by) => EDGE.change(&mut style.edge_width, *by),
        Setting::Width(by) => match tool {
            Tool::Shape | Tool::Bubble | Tool::Magnify => EDGE.change(&mut style.edge_width, *by),
            Tool::Marker | Tool::Eraser => BROAD_WIDTH.change(&mut style.width, *by),
            _ => WIDTH.change(&mut style.width, *by),
        },
        Setting::Line(line) => style.line = *line,
        Setting::Start(tip) => style.start = *tip,
        Setting::End(tip) => style.end = *tip,
        Setting::StartSize(by) => TIP.change(&mut style.start_size, *by),
        Setting::EndSize(by) => TIP.change(&mut style.end_size, *by),
        Setting::SeeThrough(by) => {
            style.see_through = PERCENT.changed(style.see_through * 100.0, *by) / 100.0;
        }
        Setting::Curved(on) => style.curved = *on,
        Setting::Smooth(on) => style.smooth = *on,
        Setting::SquareTip(on) => style.square_tip = *on,
        Setting::FollowsText(on) => style.follows_text = *on,
        Setting::Shadow(shadow) => cast(style, shadow),
        Setting::Form(form) => style.form = *form,
        Setting::Bubble(form) => style.bubble = *form,
        Setting::GrowsWithWords(on) => style.grows = *on,
        Setting::Symbol(symbol) => style.symbol = symbol.clone(),
        _ => apply_to_words(style, tool, setting),
    }
}

fn apply_to_words(style: &mut Style, tool: Tool, setting: &Setting) {
    match setting {
        Setting::Words(words) => style.words.clone_from(words),
        Setting::Font(font) => {
            let font = font.trim();
            style.font = (!font.is_empty()).then(|| font.to_string());
        }
        Setting::Bold(on) => style.bold = *on,
        Setting::Italic(on) => style.italic = *on,
        Setting::Underlined(on) => style.underlined = *on,
        Setting::Align(align) => style.align = *align,
        Setting::Size(by) => match tool {
            Tool::Symbol => SYMBOL.change(&mut style.size, *by),
            Tool::Steps => CIRCLE.change(&mut style.size, *by),
            _ => LETTERS.change(&mut style.size, *by),
        },
        Setting::LineSpace(by) => LINE_SPACE.change(&mut style.line_space, *by),
        Setting::Count(count) => style.count = *count,
        Setting::Number(number) => style.number = *number,
        Setting::NumberColor(color) if tool == Tool::Bubble => style.color = *color,
        Setting::NumberColor(color) => style.number_color = *color,
        Setting::Bigger(by) => BIGGER.change(&mut style.bigger, *by),
        Setting::Cover(cover) => style.cover = *cover,
        Setting::Strength(by) => FROM_ONE.change(&mut style.strength, *by),
        Setting::Alike(by) => ALIKE.change(&mut style.alike, *by),
        Setting::Everywhere(on) => style.everywhere = *on,
        Setting::Behind(behind) => style.behind = *behind,
        Setting::SoftEdge(by) => PERCENT.change(&mut style.soft_edge, *by),
        Setting::ColorsFromPicture(on) => style.colors_from_picture = *on,
        Setting::PicturesToo(on) => style.pictures_too = *on,
        // All others were handled before.
        _ => {}
    }
}

fn cast(style: &mut Style, setting: &ShadowSetting) {
    if let ShadowSetting::On(on) = setting {
        style.shadow = on.then(|| style.shadow.unwrap_or_default());
        return;
    }
    // Who says how a shadow looks wants one.
    let shadow = style.shadow.get_or_insert_with(Shadow::default);
    match setting {
        ShadowSetting::On(_) => {}
        ShadowSetting::Direction(direction) => shadow.direction = *direction,
        ShadowSetting::Color(color) => shadow.color = *color,
        ShadowSetting::Soft(by) => FALL.change(&mut shadow.soft, *by),
        ShadowSetting::Distance(by) => FALL.change(&mut shadow.distance, *by),
    }
}

/// The color that somebody means by "the blue one".
pub fn main_color(style: &Style, tool: Tool) -> Color {
    match tool {
        Tool::Magnify => style.edge.unwrap_or(style.color),
        Tool::Shape | Tool::Bubble => style.edge.or(style.inside).unwrap_or(style.color),
        _ => style.color,
    }
}

/// "Blue" is about what somebody sees first, such as the line, and about everything that had the same color as that.
fn recolor(style: &mut Style, tool: Tool, color: Color) {
    let old = main_color(style, tool);
    let same = |it: &mut Option<Color>| {
        if *it == Some(old) {
            *it = Some(color);
        }
    };
    match tool {
        Tool::Shape | Tool::Magnify | Tool::Bubble | Tool::Steps => {
            same(&mut style.edge);
            same(&mut style.inside);
        }
        Tool::Simplify => style.colors_from_picture = false,
        _ => {}
    }
    match style.inside {
        // The color of a bubble is that of its words, and a red bubble with white words becomes a blue one with white words.
        Some(inside) if tool == Tool::Bubble => {
            if style.color == old {
                style.color = color;
            }
            style.color = readable(style.color, inside);
        }
        _ => style.color = color,
    }
}

/// Words that could not be told from what is behind them become dark or light.
fn readable(words: Color, behind: Color) -> Color {
    const APART: f32 = 0.4;
    let far = |color: Color| (light(color) - light(behind)).abs();
    if far(words) >= APART {
        return words;
    }
    match far(Color::INK) > far(Color::WHITE) {
        true => Color::INK,
        false => Color::WHITE,
    }
}

/// Each step goes a part of the way to white. Less than nothing goes to black.
fn lighter(color: Color, steps: f32) -> Color {
    const PART: f32 = 0.18;
    if !steps.is_finite() {
        return color;
    }
    let rest = (1.0 - PART).powf(steps.abs());
    let goal = if steps > 0.0 { 255.0 } else { 0.0 };
    each(color, |part| goal + (part - goal) * rest)
}

/// Further away from gray, and a little darker.
fn stronger(color: Color, steps: f32) -> Color {
    const PART: f32 = 0.2;
    if !steps.is_finite() {
        return color;
    }
    let steps = steps.clamp(-10.0, 10.0);
    let gray = (f32::from(color.0) + f32::from(color.1) + f32::from(color.2)) / 3.0;
    each(color, |part| {
        (gray + (part - gray) * (1.0 + PART).powf(steps)) * 0.96_f32.powf(steps)
    })
}

fn each(color: Color, change: impl Fn(f32) -> f32) -> Color {
    let part = |part: u8| change(f32::from(part)).round().clamp(0.0, 255.0) as u8;
    Color(part(color.0), part(color.1), part(color.2))
}

/// So much smaller or larger with the whole picture, and still not outside of what makes sense.
pub fn scaled(style: &mut Style, tool: Tool, by: f32) {
    style.width *= by;
    style.edge_width *= by;
    style.size *= by;
    if let Some(shadow) = &mut style.shadow {
        shadow.soft *= by;
        shadow.distance *= by;
    }
    limited(style, tool);
}

/// Everything in a style that was read from a file, inside of its limits. False if a number is none.
pub fn limited(style: &mut Style, tool: Tool) -> bool {
    let mut is_fine = true;
    let mut limit = |value: &mut f32, scale: &Scale| {
        is_fine &= value.is_finite();
        *value = value.clamp(scale.least, scale.most);
    };
    let (width, size) = match tool {
        Tool::Marker | Tool::Eraser => (&BROAD_WIDTH, &LETTERS),
        Tool::Symbol => (&WIDTH, &SYMBOL),
        Tool::Steps => (&WIDTH, &CIRCLE),
        _ => (&WIDTH, &LETTERS),
    };
    limit(&mut style.width, width);
    limit(&mut style.size, size);
    limit(&mut style.edge_width, &EDGE);
    limit(&mut style.start_size, &TIP);
    limit(&mut style.end_size, &TIP);
    limit(&mut style.line_space, &LINE_SPACE);
    limit(&mut style.bigger, &BIGGER);
    limit(&mut style.strength, &FROM_ONE);
    limit(&mut style.alike, &ALIKE);
    limit(&mut style.soft_edge, &PERCENT);
    limit(&mut style.see_through, &plus(0.0..=1.0, 0.1));
    if !fits(tool, &Setting::SeeThrough(Amount::Steps(0.0))) {
        style.see_through = 0.0;
    }
    if let Some(shadow) = &mut style.shadow {
        limit(&mut shadow.soft, &FALL);
        limit(&mut shadow.distance, &FALL);
    }
    is_fine
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::editor::{Direction, Form, Tip};

    fn with(tool: Tool, settings: &[Setting]) -> Style {
        let mut style = Style::of(tool);
        apply(&mut style, tool, settings);
        style
    }

    #[test]
    fn a_shape_can_always_be_seen() {
        let none = [Setting::Edge(None), Setting::Inside(None)];
        assert!(with(Tool::Shape, &none).edge.is_some());
        let mut style = with(Tool::Shape, &[Setting::Inside(Some(Color::BLUE))]);
        apply(&mut style, Tool::Shape, &none);
        assert_eq!((style.edge, style.inside), (None, Some(Color::BLUE)));
    }

    #[test]
    fn nothing_makes_it_possible_to_see_through_what_hides_something() {
        let mut style = with(Tool::Hide, &[Setting::SeeThrough(Amount::To(90.0))]);
        assert_eq!(style.see_through, 0.0);
        // Such as from a file that somebody has changed.
        style.see_through = 0.9;
        limited(&mut style, Tool::Hide);
        assert_eq!(style.see_through, 0.0);
    }

    #[test]
    fn nothing_gets_outside_of_its_limits() {
        let wild = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1e30, 1e30, 0.0];
        for tool in Tool::ALL {
            for value in wild {
                for by in [Amount::To(value), Amount::Steps(value)] {
                    let mut style = with(
                        tool,
                        &[
                            Setting::EdgeWidth(by),
                            Setting::Width(by),
                            Setting::StartSize(by),
                            Setting::EndSize(by),
                            Setting::SeeThrough(by),
                            Setting::Size(by),
                            Setting::LineSpace(by),
                            Setting::Bigger(by),
                            Setting::Strength(by),
                            Setting::Alike(by),
                            Setting::SoftEdge(by),
                            Setting::Lighter(value),
                            Setting::Stronger(value),
                            Setting::Shadow(ShadowSetting::Soft(by)),
                            Setting::Shadow(ShadowSetting::Distance(by)),
                        ],
                    );
                    let before = style.clone();
                    assert!(limited(&mut style, tool), "{tool:?} {by:?}");
                    assert_eq!(before, style, "{tool:?} {by:?}");
                }
            }
        }
    }

    #[test]
    fn a_step_back_comes_to_the_same() {
        for (tool, setting) in [
            (Tool::Text, Setting::Size as fn(Amount) -> Setting),
            (Tool::Arrow, Setting::Width),
            (Tool::Marker, Setting::Width),
            (Tool::Shape, Setting::SeeThrough),
        ] {
            let start = Style::of(tool);
            let up = with(tool, &[setting(Amount::Steps(1.0))]);
            let back = with(
                tool,
                &[setting(Amount::Steps(1.0)), setting(Amount::Steps(-1.0))],
            );
            assert_ne!(up, start, "{tool:?}");
            assert_eq!(back.size, start.size);
            assert_eq!(back.width, start.width);
            assert!((back.see_through - start.see_through).abs() < 0.001);
        }
    }

    #[test]
    fn blue_is_about_what_can_be_seen() {
        let blue = |tool, before: &[Setting]| {
            with(tool, &[before, &[Setting::Color(Color::BLUE)]].concat())
        };
        assert_eq!(blue(Tool::Shape, &[]).edge, Some(Color::BLUE));
        assert_eq!(blue(Tool::Magnify, &[]).edge, Some(Color::BLUE));
        let filled = [Setting::Inside(Some(Color::RED)), Setting::Edge(None)];
        assert_eq!(blue(Tool::Shape, &filled).inside, Some(Color::BLUE));
        let none = [Setting::Inside(None), Setting::Edge(None)];
        assert_eq!(blue(Tool::Shape, &none).edge, Some(Color::BLUE));
        let bubble = blue(Tool::Bubble, &[]);
        assert_eq!(
            (bubble.inside, bubble.edge, bubble.color),
            (Some(Color::BLUE), None, Color::WHITE)
        );
        let open = [
            Setting::Inside(Some(Color::WHITE)),
            Setting::Edge(Some(Color::INK)),
            Setting::NumberColor(Color::INK),
        ];
        let bubble = blue(Tool::Bubble, &open);
        assert_eq!(
            (bubble.inside, bubble.edge, bubble.color),
            (Some(Color::WHITE), Some(Color::BLUE), Color::BLUE)
        );
        assert!(!blue(Tool::Simplify, &[]).colors_from_picture);
    }

    #[test]
    fn the_words_of_a_bubble_can_always_be_read() {
        let bubble = |color| with(Tool::Bubble, &[Setting::Color(color)]);
        assert_eq!(bubble(Color::WHITE).color, Color::INK);
        assert_eq!(bubble(Color::YELLOW).color, Color::INK);
        assert_eq!(bubble(Color::INK).color, Color::WHITE);
        // Who chooses the color of the words gets it.
        let words = with(Tool::Bubble, &[Setting::NumberColor(Color::RED)]);
        assert_eq!(words.color, Color::RED);
        assert_eq!(words.inside, Some(Color::RED));
    }

    #[test]
    fn lighter_and_stronger_can_be_seen() {
        let sum = |color: Color| i32::from(color.0) + i32::from(color.1) + i32::from(color.2);
        let light = with(Tool::Arrow, &[Setting::Lighter(1.0)]).color;
        assert!(sum(light) > sum(Color::RED) + 30);
        let strong = with(Tool::Arrow, &[Setting::Stronger(1.0)]).color;
        assert!(strong.1 < Color::RED.1 && strong.2 < Color::RED.2);
        assert_eq!(
            with(Tool::Arrow, &[Setting::Lighter(1e9)]).color,
            Color::WHITE
        );
    }

    #[test]
    fn nobody_can_see_through_what_is_hidden() {
        let mut style = Style::of(Tool::Hide);
        let see_through = [Setting::SeeThrough(Amount::To(90.0))];
        assert!(!apply(&mut style, Tool::Hide, &see_through));
        assert_eq!(style, Style::of(Tool::Hide));
    }

    #[test]
    fn a_setting_changes_only_what_it_fits() {
        let arrow = with(
            Tool::Arrow,
            &[Setting::Bold(true), Setting::Start(Tip::Dot)],
        );
        assert!(!arrow.bold);
        assert_eq!(arrow.start, Tip::Dot);
        assert_eq!(
            with(Tool::Shape, &[Setting::Form(Form::Star)]).form,
            Form::Star
        );
    }

    #[test]
    fn a_shadow_appears_as_soon_as_somebody_describes_it() {
        let direction = ShadowSetting::Direction(Direction::Left);
        let style = with(Tool::Arrow, &[Setting::Shadow(direction)]);
        assert_eq!(style.shadow.unwrap().direction, Direction::Left);
        let off = Setting::Shadow(ShadowSetting::On(false));
        let style = with(Tool::Magnify, std::slice::from_ref(&off));
        assert_eq!(style.shadow, None);
    }

    #[test]
    fn as_many_times_as_big_or_in_percent() {
        assert_eq!(factor(Amount::To(2.0)), 2.0);
        assert_eq!(factor(Amount::To(50.0)), 0.5);
        assert!(factor(Amount::Steps(-1.0)) < 1.0);
        for wild in [f32::NAN, f32::INFINITY, -3.0, 0.0] {
            let factor = factor(Amount::To(wild));
            assert!((0.05..=20.0).contains(&factor));
        }
    }
}
