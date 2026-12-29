//! What a list can say to one more thing that is to be selected in it.

use openctrl_core::screen::Trouble;

pub fn not_in_a_list() -> Trouble {
    Trouble::Failed("Only things in a list can be selected together, and this is in none.".into())
}

/// Whoever goes on after that would copy or delete too little.
pub fn not_kept() -> Trouble {
    let why = "This list did not select it together with the others. Look at what is selected now.";
    Trouble::Failed(why.into())
}
