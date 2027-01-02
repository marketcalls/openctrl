//! How a control is found again: by what a person would go by, never by its number.

use super::request::is_in;
use super::sight::mark;
use crate::screen::{Control, Look, Role, Window};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Spot {
    #[serde(with = "RoleName")]
    pub role: Role,
    pub name: String,
    /// Not for a file. Its name says which one it is, and the rest of the row only how big and how old.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<String>,
    /// From the corner of the window. Only without a name, because then nothing else tells what it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<(i32, i32)>,
}

impl Spot {
    pub fn of(control: &Control, window: Option<&Window>) -> Spot {
        let nameless = control.name.trim().is_empty();
        let corner = window.map(|window| window.place).unwrap_or_default();
        let from = |edge: f32, at: f32| (at - edge).round() as i32;
        Spot {
            role: control.role,
            name: control.name.clone(),
            row: control.row.clone().filter(|_| !is_file(&control.name)),
            place: nameless.then(|| {
                (
                    from(corner.x, control.place.x),
                    from(corner.y, control.place.y),
                )
            }),
        }
    }

    /// The only control that fits. Nothing if there are several, or if there may be more of them than the list shows.
    pub fn find<'l>(&self, look: &'l Look) -> Option<&'l Control> {
        let window = look.window.as_ref();
        // What can be used comes before the texts. So if there are texts, only texts are missing.
        let texts = [Role::Text, Role::Heading, Role::Image];
        let last = look.controls.last().map(|last| last.role);
        let only_texts = is_used(self.role) && last.is_some_and(|last| texts.contains(&last));
        if look.cut && !only_texts {
            return None;
        }
        let same = |control: &&Control| Spot::of(control, window) == *self;
        let mut fits = look.controls.iter().filter(same);
        fits.next().filter(|_| fits.next().is_none())
    }

    pub fn is_list(&self) -> bool {
        matches!(self.role, Role::List | Role::Table)
    }

    pub fn mark(&self) -> u64 {
        let role = format!("{:?}", self.role);
        let row = self.row.as_deref().unwrap_or_default();
        let place = format!("{:?}", self.place);
        mark([role.as_str(), &self.name, row, &place])
    }
}

/// What is in it or how it is set, and whether it can be used.
pub(super) fn state(control: &Control) -> u64 {
    let value = control.value.as_deref().unwrap_or_default();
    // A button that is a whole chat has its last message there, and that is another one every time.
    let is_a_setting = matches!(value, "on" | "off" | "mixed" | "selected");
    let value = match control.role {
        Role::Button if !is_a_setting => "",
        _ => value,
    };
    mark([value, if control.enabled { "" } else { "off" }])
}

/// A part of the app that is there to be used, and not something that is shown in it.
pub(super) fn is_used(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::Link
            | Role::MenuItem
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::Tab
            | Role::PopUpButton
            | Role::Slider
            | Role::TextField
            | Role::TextArea
    )
}

const FILES: &str = "\
    aac avi bmp csv doc docx epub flac gif gz heic html ics jpeg jpg json key log m4a md mkv mov mp3 mp4 numbers odp ods odt \
    ogg pages pdf png ppt pptx psd rar rtf svg tar tif tiff tsv txt vcf wav webp xls xlsx xml yaml yml zip";

/// Whether it ends as the name of a file that people write or get.
pub(crate) fn is_file(name: &str) -> bool {
    let ending = name.trim().rsplit_once('.');
    ending.is_some_and(|(name, ending)| !name.is_empty() && is_in(FILES, &ending.to_lowercase()))
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Role", rename_all = "snake_case")]
enum RoleName {
    Button,
    Link,
    MenuItem,
    CheckBox,
    RadioButton,
    Switch,
    Tab,
    PopUpButton,
    Slider,
    TextField,
    TextArea,
    PasswordField,
    List,
    Table,
    Row,
    Cell,
    Heading,
    Text,
    Image,
    Dialog,
    Group,
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::{ControlId, Place};

    fn control(role: Role, name: &str, row: Option<&str>) -> Control {
        Control {
            role,
            name: name.into(),
            row: row.map(Into::into),
            enabled: true,
            ..Control::default()
        }
    }

    fn look(controls: Vec<Control>) -> Look {
        let number = |(id, control): (usize, Control)| Control {
            id: ControlId(id as u32),
            ..control
        };
        Look {
            controls: controls.into_iter().enumerate().map(number).collect(),
            ..Look::default()
        }
    }

    fn found(spot: &Control, look: &Look) -> Option<u32> {
        Spot::of(spot, None).find(look).map(|found| found.id.0)
    }

    #[test]
    fn a_control_is_found_by_role_name_and_row_wherever_it_is_now() {
        let delete = |row| control(Role::Button, "Delete", Some(row));
        let link = control(Role::Link, "Delete", Some("Two"));
        let list = look(vec![delete("One"), link, delete("Two")]);
        assert_eq!(found(&delete("Two"), &list), Some(2));
        assert_eq!(found(&delete("Three"), &list), None);
        let twice = look(vec![delete("Two"), delete("One"), delete("Two")]);
        assert_eq!(found(&delete("Two"), &twice), None);
    }

    #[test]
    fn a_file_is_known_by_its_name_and_not_by_its_age() {
        let file = |row| control(Role::Cell, "plan.txt", Some(row));
        let today = look(vec![file("plan.txt 2 KB today")]);
        assert_eq!(found(&file("plan.txt 1 KB yesterday"), &today), Some(0));
        // A message is known by its whole row, because there can be a newer one from the same person.
        let message = |row| control(Role::Cell, "Sam", Some(row));
        let today = look(vec![message("Sam Lunch? 10:42")]);
        assert_eq!(found(&message("Sam Hello 9:15"), &today), None);
        for name in ["J.Smith", "example.com", "1.50", ".txt", "Notes"] {
            assert!(!is_file(name), "{name}");
        }
    }

    #[test]
    fn a_control_without_a_name_has_to_be_at_its_old_place() {
        let field = |y| Control {
            place: Place {
                y,
                ..Place::default()
            },
            ..control(Role::TextArea, "", None)
        };
        assert_eq!(found(&field(20.0), &look(vec![field(20.0)])), Some(0));
        assert_eq!(found(&field(20.0), &look(vec![field(90.0)])), None);
        // The window as a whole may move.
        let moved = Window {
            place: Place {
                y: 70.0,
                ..Place::default()
            },
            ..Window::default()
        };
        let there = Spot::of(&field(20.0), None);
        let now = Look {
            window: Some(moved),
            ..look(vec![field(90.0)])
        };
        assert!(there.find(&now).is_some());
    }

    #[test]
    fn in_a_list_that_was_cut_there_may_be_another_one() {
        let save = control(Role::Button, "Save", None);
        let mut cut = look(vec![save.clone(), control(Role::Button, "Open", None)]);
        assert_eq!(found(&save, &cut), Some(0));
        cut.cut = true;
        assert_eq!(found(&save, &cut), None);
        cut.controls.push(control(Role::Text, "Hello", None));
        assert_eq!(found(&save, &cut), Some(0), "only texts are missing");
        assert_eq!(found(&control(Role::Text, "Hello", None), &cut), None);
    }

    #[test]
    fn a_new_message_in_a_chat_is_no_other_setting_of_its_button() {
        let with = |role, value: &str| {
            state(&Control {
                value: Some(value.into()),
                ..control(role, "Kim Lee", None)
            })
        };
        let chat = |last| with(Role::Button, last);
        assert_eq!(chat("Lunch at one?"), chat("See you there"));
        assert_ne!(chat("selected"), chat("Lunch at one?"));
        for (role, one, other) in [
            (Role::TextField, "Kim", "Sam"),
            (Role::Switch, "on", "off"),
            (Role::PopUpButton, "Red", "Blue"),
        ] {
            assert_ne!(with(role, one), with(role, other), "{role:?}");
        }
    }
}
