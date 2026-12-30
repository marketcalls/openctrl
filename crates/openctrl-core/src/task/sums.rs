//! A calculator has no field to type into, but it takes keys. An AI that presses the buttons one by one hits a wrong one now and
//! then, and nobody notices the wrong number.

use crate::action::{Action, Keys};
use crate::safety::is_calculator;
use crate::screen::Look;

/// More than this is no sum that anybody would say.
const LONGEST: usize = 100;

/// The keys for a sum such as "1312 ÷ 6 =", if this step types one into a calculator. Empty for everything else.
pub(super) fn steps(look: &Look, action: &Action) -> Vec<Action> {
    match action {
        Action::Type(id, sum) if is_calculator(&look.front.id) => {
            let press = |key| Action::Key(*id, key);
            keys(sum).into_iter().map(press).collect()
        }
        _ => Vec::new(),
    }
}

fn keys(sum: &str) -> Vec<Keys> {
    let letters = sum.trim().chars().filter(|it| *it != ' ');
    let keys: Option<Vec<_>> = letters.map(key).collect();
    keys.filter(|keys| keys.len() <= LONGEST)
        .unwrap_or_default()
}

fn key(letter: char) -> Option<Keys> {
    let letter = match letter {
        '×' | 'x' | '·' => '*',
        '÷' => '/',
        '−' | '–' => '-',
        '0'..='9' | '+' | '-' | '*' | '/' | '.' | ',' | '(' | ')' | '%' | '=' => letter,
        _ => return None,
    };
    Some(Keys {
        key: letter.into(),
        ..Keys::default()
    })
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::super::real::real;
    use crate::scene::Scene;

    fn calculator(id: &str) -> Pane {
        let digits = ["1", "2", "3", "7"].map(|name| button(name, Effect::Nothing));
        let mut pane = pane(5, "Calculator", "Calculator", digits.into());
        pane.window.app.id = id.into();
        pane
    }

    #[test]
    fn a_whole_sum_goes_into_a_calculator_in_one_step() {
        for id in [
            "com.apple.calculator",
            "CalculatorApp.exe",
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
        ] {
            let reply = says([types("7", "(12 × 3) ÷ 2 − 1.5%=")]);
            let mut stage = real(vec![calculator(id)], [reply, says([done("16.5")])]);
            stage.play("how much is 12 times 3 by 2 minus 1.5 percent?");
            let told = stage.told_ai(1);
            assert!(
                told.contains("Typing (12 × 3) ÷ 2 − 1.5%=\": done"),
                "{told}"
            );
            let pressed = "(12*3)/2-1.5%=";
            let pressed: Vec<_> = pressed
                .chars()
                .map(|key| format!("{key} 7 in Calculator"))
                .collect();
            assert_eq!(stage.inputs(), pressed, "{id}");
            // The bar does not flicker from key to key.
            let mut shown: Vec<_> = stage
                .person
                .scenes
                .iter()
                .filter_map(|scene| match scene {
                    Scene::Working(it) => Some(it.now().to_owned()),
                    _ => None,
                })
                .collect();
            shown.dedup();
            shown.retain(|it| it.starts_with(['P', 'T']));
            assert_eq!(shown, ["Typing (12 × 3) ÷ 2 − 1.5%="], "{id}");
        }
    }

    /// A word is no sum, and in any other app the same step would press shortcuts.
    #[test]
    fn nothing_else_is_pressed_key_by_key() {
        for (app, text) in [("com.apple.calculator", "clear"), ("example.notes", "1+2=")] {
            let reply = says([types("7", text)]);
            let mut stage = real(vec![calculator(app)], [reply]);
            stage.play("do it");
            let pressed = stage.inputs().len();
            assert!(pressed <= 1, "{app} {text}: {:?}", stage.inputs());
        }
    }
}
