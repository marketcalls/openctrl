//! Which microphone openctrl takes.

use super::{Kind, Microphone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice<'a> {
    pub microphone: &'a Microphone,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The person chose it in openctrl. If they did and it says something else here, theirs is not connected.
    Wanted,
    /// The system uses it.
    System,
    /// The system uses a headset, and its music should stay as it is.
    InsteadOfHeadset,
    /// There is no other one, so the music of the headset gets worse meanwhile. Say so.
    OnlyHeadset,
}

/// `wanted` is the id that the person chose. Nothing if there is no microphone.
pub fn choose<'a>(all: &'a [Microphone], wanted: Option<&str>) -> Option<Choice<'a>> {
    let choice = |why| move |microphone| Choice { microphone, why };
    let theirs = all.iter().find(|one| Some(one.id.as_str()) == wanted);
    if let Some(theirs) = theirs {
        return Some(choice(Why::Wanted)(theirs));
    }
    let of_kind = |kind| all.iter().find(move |one| one.kind == kind);
    let near = [Kind::BuiltIn, Kind::Cable, Kind::Unknown]
        .into_iter()
        .find_map(of_kind);
    match all.iter().find(|one| one.is_default) {
        Some(headset) if headset.kind == Kind::Bluetooth => near
            .map(choice(Why::InsteadOfHeadset))
            .or(Some(choice(Why::OnlyHeadset)(headset))),
        Some(default) => Some(choice(Why::System)(default)),
        None => near
            .map(choice(Why::System))
            .or_else(|| of_kind(Kind::Bluetooth).map(choice(Why::OnlyHeadset)))
            .or_else(|| all.first().map(choice(Why::System))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn microphone(id: &str, kind: Kind) -> Microphone {
        Microphone {
            id: id.into(),
            name: format!("{id} microphone"),
            kind,
            is_default: false,
        }
    }

    fn default(id: &str, kind: Kind) -> Microphone {
        Microphone {
            is_default: true,
            ..microphone(id, kind)
        }
    }

    fn chosen(all: &[Microphone], wanted: Option<&str>) -> Option<(String, Why)> {
        choose(all, wanted).map(|choice| (choice.microphone.id.clone(), choice.why))
    }

    fn is(id: &str, why: Why) -> Option<(String, Why)> {
        Some((id.into(), why))
    }

    #[test]
    fn a_bluetooth_headset_keeps_its_music_if_there_is_another_microphone() {
        let headset = default("headset", Kind::Bluetooth);
        let desk = microphone("desk", Kind::Cable);
        let laptop = microphone("laptop", Kind::BuiltIn);
        let all = [headset.clone(), desk.clone(), laptop];
        assert_eq!(chosen(&all, None), is("laptop", Why::InsteadOfHeadset));
        let all = [headset.clone(), desk];
        assert_eq!(chosen(&all, None), is("desk", Why::InsteadOfHeadset));
        assert_eq!(chosen(&[headset], None), is("headset", Why::OnlyHeadset));
    }

    /// A phone nearby, or a program that hands on what another one plays: nobody would expect to speak into those.
    #[test]
    fn it_never_takes_a_microphone_that_is_somewhere_else_by_itself() {
        let headset = default("headset", Kind::Bluetooth);
        let phone = microphone("phone", Kind::Elsewhere);
        let all = [phone.clone(), headset];
        assert_eq!(chosen(&all, None), is("headset", Why::OnlyHeadset));
        let phone = Microphone {
            is_default: true,
            ..phone
        };
        let laptop = microphone("laptop", Kind::BuiltIn);
        assert_eq!(chosen(&[laptop, phone], None), is("phone", Why::System));
    }

    #[test]
    fn what_the_person_chose_counts_also_if_it_is_a_headset() {
        let laptop = default("laptop", Kind::BuiltIn);
        let headset = microphone("headset", Kind::Bluetooth);
        let all = [laptop.clone(), headset];
        assert_eq!(chosen(&all, Some("headset")), is("headset", Why::Wanted));
        assert_eq!(
            chosen(&[laptop], Some("headset")),
            is("laptop", Why::System)
        );
    }

    #[test]
    fn there_may_be_no_default_and_no_microphone() {
        assert_eq!(chosen(&[], None), None);
        assert_eq!(chosen(&[], Some("desk")), None);
        let desk = microphone("desk", Kind::Unknown);
        assert_eq!(chosen(&[desk], None), is("desk", Why::System));
    }
}
