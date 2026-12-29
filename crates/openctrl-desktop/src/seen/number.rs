//! A number for a slider.

use openctrl_core::screen::Trouble;

pub fn number_in(wanted: &str) -> Result<f64, Trouble> {
    let number: Option<f64> = wanted.trim().parse().ok();
    number
        .filter(|it| it.is_finite())
        .ok_or_else(|| Trouble::Failed("This control takes a number.".into()))
}

/// Some apps would take the largest one instead, and a volume at its largest can hurt.
pub fn is_between(wanted: f64, least: Option<f64>, most: Option<f64>) -> Result<(), Trouble> {
    match (least, most) {
        (Some(least), Some(most)) if most > least && !(least..=most).contains(&wanted) => {
            Err(Trouble::Failed(format!(
                "This control takes a number from {least} to {most}."
            )))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_that_makes_no_sense_is_not_sent() {
        assert_eq!(number_in(" 20 "), Ok(20.0));
        for wanted in ["", "loud", "NaN", "inf"] {
            assert!(number_in(wanted).is_err(), "{wanted}");
        }
    }

    #[test]
    fn a_number_lies_between_the_ends_that_a_slider_names() {
        let is_fine = |wanted, least, most| is_between(wanted, least, most).is_ok();
        for wanted in [0.0, 0.4, 1.0] {
            assert!(is_fine(wanted, Some(0.0), Some(1.0)), "{wanted}");
        }
        for wanted in [-0.1, 1.1, 40.0] {
            assert!(!is_fine(wanted, Some(0.0), Some(1.0)), "{wanted}");
        }
        // Some say nothing, or the same for both.
        assert!(is_fine(40.0, None, Some(1.0)) && is_fine(40.0, Some(0.0), Some(0.0)));
    }
}
