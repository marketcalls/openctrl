//! Whether one can see through a window, by what Windows says about it. In a picture something hidden is only safe behind a window that
//! lets nothing through. Only computes.

/// Parts of the style of a window, with the numbers of Windows, see
/// <https://learn.microsoft.com/en-us/windows/win32/winmsg/extended-window-styles>.
const LAYERED: u32 = 0x0008_0000;
/// Windows keeps no picture of it. It is drawn by other means, and those can make every point as thin as they like.
const DRAWS_ITSELF: u32 = 0x0020_0000;
/// One sees it on the screen, and in a picture one sees what lies behind it, see
/// <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity>. With the other number that an app
/// can choose, a picture shows black there.
const IN_NO_PICTURE: u32 = 0x11;

/// What Windows says about one window.
#[derive(Clone, Copy, Debug)]
pub struct About {
    /// The extended one.
    pub style: u32,
    /// It is cut into some form, such as a circle.
    pub has_shape: bool,
    /// What its app wants of pictures. Nothing if Windows does not say it.
    pub affinity: Option<u32>,
    /// How thick all of it is, if that is the only thing that makes it thin.
    pub alpha: Option<u8>,
}

/// Whether nothing behind this window can be seen through it in a picture. If in doubt, something can.
pub fn is_solid(about: &About) -> bool {
    let has = |one: u32| about.style & one != 0;
    let is_in_pictures = about.affinity.is_some_and(|it| it != IN_NO_PICTURE);
    let is_thin = has(DRAWS_ITSELF) || has(LAYERED) && about.alpha != Some(u8::MAX);
    is_in_pictures && !about.has_shape && !is_thin
}

#[cfg(test)]
mod tests {
    use super::*;

    const USUAL: About = About {
        style: 0x0000_0100,
        has_shape: false,
        affinity: Some(0),
        alpha: None,
    };

    #[test]
    fn a_usual_window_hides_what_is_behind_it() {
        assert!(is_solid(&USUAL));
        let layered = |alpha| About {
            style: USUAL.style | LAYERED,
            alpha,
            ..USUAL
        };
        assert!(is_solid(&layered(Some(255))));
        assert!(!is_solid(&layered(Some(254))) && !is_solid(&layered(None)));
        let round = About {
            has_shape: true,
            ..USUAL
        };
        assert!(!is_solid(&round));
    }

    /// Such as the window of a meeting, which its app keeps out of pictures. The person sees only that one, and the picture would show
    /// what is hidden below it.
    #[test]
    fn a_window_that_is_in_no_picture_hides_nothing_there() {
        let wants = |affinity| About { affinity, ..USUAL };
        assert!(!is_solid(&wants(Some(IN_NO_PICTURE))));
        assert!(!is_solid(&wants(None)), "nobody knows it");
        assert!(is_solid(&wants(Some(1))), "a picture shows black there");
    }

    #[test]
    fn nobody_knows_what_shines_through_a_window_that_draws_itself() {
        let thin = About {
            style: USUAL.style | DRAWS_ITSELF,
            ..USUAL
        };
        assert!(!is_solid(&thin));
    }
}
