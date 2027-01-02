//! What the tests with a real window share, on both systems.

use openctrl_core::safety::{Question, Rules, Told};
use openctrl_core::screen::{Desktop, Signal};
use openctrl_core::taking::{NotTaken, Shot, Take, Taken, What};
use openctrl_core::task::{Consent, Hands, Person};
use openctrl_core::{Scene, Wish};
use std::time::Instant;

/// Is asked nothing, because a picture needs no answer.
struct Nobody;

impl Person for Nobody {
    fn show(&mut self, _: Scene) {}

    fn allows(&mut self, _: &Question, _: bool, _: &Signal) -> Consent {
        Consent::No
    }

    fn answers(&mut self, _: &str, _: &str, _: &[String], _: &Signal) -> Option<Wish> {
        None
    }

    fn wait_for_resume(&mut self, _: &Signal) {}

    fn added(&mut self) -> Vec<Wish> {
        Vec::new()
    }
}

/// The whole way, as the app goes it.
pub fn take(desktop: &mut dyn Desktop, what: What) -> Result<Taken, NotTaken> {
    let rules = Rules::default();
    let told = Told {
        words: Some("take a picture of this".into()),
        ..Told::default()
    };
    let mut hands = Hands {
        desktop,
        person: &mut Nobody,
        judge: &|action, target, told| rules.judge(action, target, told),
        signal: &Signal::default(),
        presenter: None,
        did: false,
        entered: false,
    };
    let begin = Instant::now();
    let taken = super::take(&Take::of(what), &told, &rules, &mut hands);
    println!("{taken:?} after {:?}", begin.elapsed());
    taken
}

/// How many pixels are clearly another color, of a hundred.
pub fn differs(a: &Shot, b: &Shot) -> usize {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let pixels = a.rgba.as_chunks::<4>().0.iter().zip(b.rgba.as_chunks().0);
    let is_other =
        |(a, b): &(&[u8; 4], &[u8; 4])| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 8);
    pixels.filter(is_other).count() * 400 / a.rgba.len()
}
