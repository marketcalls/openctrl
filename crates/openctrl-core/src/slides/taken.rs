//! How a slide was set that came from a longer one. Alone it would look different: a part has more room than all of them had together.
//! Every change writes the whole file again, and nobody wants the slides that were not meant to look different then.

use super::Field;
use serde::{Deserialize, Serialize};

/// What was found for it. Whatever is not there is found anew, and so is what no longer fits.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Taken {
    /// How many times larger or smaller than usual the title is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<i32>,
    /// Everything else on it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Setting>,
    /// Of the columns of a table, which are as wide on all of its slides.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub widths: Vec<f32>,
}

/// How something is set that has to fit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    /// Times larger or smaller than usual.
    pub step: i32,
    pub form: Form,
}

/// How it uses the room. What the last two mean depends on what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Usual,
    /// Takes all of the width.
    Wide,
    /// As wide, and with less room between the points or around the texts of a table.
    Tight,
    /// The text stands below the number and not beside it.
    Below,
}

impl Taken {
    /// Whatever gets another content has to find its size anew. `larger` says how many steps larger a wish makes it, so that "smaller"
    /// is also smaller than what one sees.
    pub(super) fn changes(&mut self, field: &Field, larger: i32) {
        match field {
            Field::Title(_) => self.title = None,
            Field::TitleSize(_) => self.title = self.title.map(|step| step + larger),
            Field::Points(_)
            | Field::Columns(_)
            | Field::Number(_)
            | Field::Table(_)
            | Field::Picture(_) => {
                self.text = None;
                self.widths.clear();
            }
            Field::TextSize(_) => {
                if let Some(text) = &mut self.text {
                    text.step += larger;
                }
                self.widths.clear();
            }
            Field::Under(_) | Field::Notes(_) => {}
        }
    }
}
