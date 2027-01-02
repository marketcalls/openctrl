//! What has a number on the screen, and what openctrl does as soon as the person says one of them.

use super::filming;
use super::taking::Several;
use crate::job::Job;
use openctrl_core::Wish;
use openctrl_core::touch::{self, Numbered};

pub enum Numbers {
    /// It is clicked.
    Touch(Numbered),
    /// A picture of it is wanted.
    Picture(Several),
    /// This window is recorded.
    Film(filming::Several),
}

impl Numbers {
    /// Nothing if the words are no number that is there.
    pub fn chosen(&self, wish: &Wish) -> Option<Job> {
        let read = |words: &str| match self {
            Numbers::Touch(numbered) => {
                let touch = touch::read_number(words, numbered)?;
                Some(Job::touch(wish.clone(), touch))
            }
            Numbers::Picture(several) => several.chosen(words, wish),
            Numbers::Film(several) => several.chosen(words, wish),
        };
        read(wish.in_english()).or_else(|| read(&wish.words))
    }
}
