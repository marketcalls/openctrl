//! The colours. Every other file asks here, so that light, dark and the person's own accent colour work everywhere.

use gpui::{Rgba, rgb, rgba};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub surface: Rgba,
    /// Behind the list of pages in settings.
    pub side: Rgba,
    /// Behind quiet buttons and quoted text.
    pub quiet: Rgba,
    pub quiet_hover: Rgba,
    pub line: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    /// The one main button.
    pub action: Rgba,
    pub on_action: Rgba,
    /// Only for the pointer and what it is about.
    pub pointer: Rgba,
    pub step: Rgba,
    pub danger: Rgba,
    pub warning: Rgba,
    pub success: Rgba,
    /// Around a field.
    pub edge: Rgba,
    pub switch_off: Rgba,
    /// Behind the name of a key, on a quiet button and on the main one.
    pub key: Rgba,
    pub key_on_action: Rgba,
    pub selection: Rgba,
    /// Behind the picture in the editor.
    pub desk: Rgba,
    /// Behind what is chosen in a list and among the tools.
    pub chosen: Rgba,
    /// The one of a few choices beside each other that is set.
    pub raised: Rgba,
    /// What the knob of a slider has not reached yet.
    pub track: Rgba,
}

impl Theme {
    /// `accent` only if the person chose one in the system. Otherwise openctrl has its own.
    pub fn new(dark: bool, accent: Option<Rgba>) -> Theme {
        let mut theme = if dark { dark_theme() } else { light_theme() };
        if let Some(accent) = accent {
            (theme.action, theme.on_action) = main_button(accent);
            let light = theme.on_action == rgb(0xffffff);
            theme.key_on_action = rgba(if light { DARK_KEY } else { LIGHT_KEY });
        }
        theme
    }

    pub fn is_dark(&self) -> bool {
        self.surface == dark_theme().surface
    }
}

/// White text where the colour is nearly dark enough for it, and then the colour gets as dark as needed. Otherwise dark text.
fn main_button(accent: Rgba) -> (Rgba, Rgba) {
    let white = rgb(0xffffff);
    if contrast(white, accent) < 3.0 {
        return (accent, light_theme().text);
    }
    let mut action = accent;
    while contrast(white, action) < READABLE {
        for part in [&mut action.r, &mut action.g, &mut action.b] {
            *part *= 0.97;
        }
    }
    (action, white)
}

const READABLE: f32 = 4.5;

/// From 1 to 21, as the accessibility guidelines for the web define it. Text needs 4.5.
fn contrast(a: Rgba, b: Rgba) -> f32 {
    let light = |color: Rgba| {
        let part = |c: f32| match c {
            c if c <= 0.04045 => c / 12.92,
            c => ((c + 0.055) / 1.055).powf(2.4),
        };
        0.2126 * part(color.r) + 0.7152 * part(color.g) + 0.0722 * part(color.b)
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// With light text on it, and with dark text.
const DARK_KEY: u32 = 0xffffff24;
const LIGHT_KEY: u32 = 0x1f112614;

fn light_theme() -> Theme {
    Theme {
        surface: rgb(0xffffff),
        side: rgb(0xf7f6f8),
        quiet: rgb(0xf2f0f3),
        quiet_hover: rgb(0xe9e6eb),
        line: rgb(0xe3dfe5),
        text: rgb(0x1f1126),
        muted: rgb(0x625968),
        action: rgb(0x320044),
        on_action: rgb(0xffffff),
        pointer: rgb(0xff3b74),
        step: rgb(0xf68479),
        danger: rgb(0xb3261e),
        warning: rgb(0x8a5300),
        success: rgb(0x1b7a4b),
        edge: rgb(0x8d8394),
        switch_off: rgb(0x8d8394),
        key: rgba(LIGHT_KEY),
        key_on_action: rgba(DARK_KEY),
        selection: rgba(0xff3b7433),
        desk: rgb(0xeceaee),
        chosen: rgb(0xe6e2e9),
        raised: rgb(0xffffff),
        track: rgb(0xdcd7df),
    }
}

fn dark_theme() -> Theme {
    Theme {
        surface: rgb(0x1d1721),
        side: rgb(0x17121a),
        quiet: rgb(0x2c2531),
        quiet_hover: rgb(0x382f3e),
        line: rgb(0x3a3240),
        text: rgb(0xf5f1f7),
        muted: rgb(0xb3a9b9),
        action: rgb(0xf5f1f7),
        on_action: rgb(0x1f1126),
        pointer: rgb(0xff5c8a),
        step: rgb(0xf68479),
        danger: rgb(0xff8a80),
        warning: rgb(0xf2b84b),
        success: rgb(0x6fd3a0),
        edge: rgb(0x7d7185),
        switch_off: rgb(0x7d7185),
        key: rgba(DARK_KEY),
        key_on_action: rgba(LIGHT_KEY),
        selection: rgba(0xff5c8a4d),
        desk: rgb(0x120e15),
        chosen: rgb(0x3a3240),
        raised: rgb(0x4a404f),
        track: rgb(0x3a3240),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_text_can_be_read_in_light_and_dark() {
        for dark in [false, true] {
            let theme = Theme::new(dark, None);
            for (name, text, ground) in [
                ("text", theme.text, theme.surface),
                ("text on quiet", theme.text, theme.quiet),
                ("text on hover", theme.text, theme.quiet_hover),
                ("muted", theme.muted, theme.surface),
                ("muted on quiet", theme.muted, theme.quiet),
                ("action", theme.on_action, theme.action),
                ("danger", theme.danger, theme.quiet),
                ("warning", theme.warning, theme.surface),
                ("success", theme.success, theme.surface),
                ("success on quiet", theme.success, theme.quiet),
                ("text on the side", theme.text, theme.side),
                ("muted on the side", theme.muted, theme.side),
                ("text on what is chosen", theme.text, theme.chosen),
                ("muted on what is chosen", theme.muted, theme.chosen),
                ("text on the raised choice", theme.text, theme.raised),
            ] {
                let contrast = contrast(text, ground);
                assert!(
                    contrast >= READABLE,
                    "{name}, dark: {dark}, is {contrast:.1}"
                );
            }
        }
    }

    /// What shows where a control is, and whether it is on. The guidelines ask for 3 there.
    #[test]
    fn fields_and_switches_can_be_seen_in_light_and_dark() {
        for dark in [false, true] {
            let theme = Theme::new(dark, None);
            for color in [theme.edge, theme.switch_off] {
                assert!(contrast(color, theme.surface) >= 3.0, "dark: {dark}");
            }
        }
    }

    /// The accent colours that the system offers, from red to graphite.
    const ACCENTS: [u32; 8] = [
        0x007aff, 0xa550a7, 0xf74f9e, 0xff5257, 0xf7821b, 0xffc600, 0x62ba46, 0x8c8c8c,
    ];

    #[test]
    fn a_chosen_accent_colour_fills_the_main_button_and_its_text_stays_readable() {
        for dark in [false, true] {
            for accent in ACCENTS {
                let theme = Theme::new(dark, Some(rgb(accent)));
                assert_ne!(theme.action, Theme::new(dark, None).action);
                let contrast = contrast(theme.on_action, theme.action);
                assert!(contrast >= READABLE, "{accent:06x} is {contrast:.1}");
                // The key on it has the shade of the text, or it would look like a hole.
                let light = |color: Rgba| color.r > 0.5;
                assert_eq!(light(theme.key_on_action), light(theme.on_action));
                // Still the pointer of openctrl.
                assert_eq!(theme.pointer, Theme::new(dark, None).pointer);
            }
        }
        // Dark enough already, so it stays exactly as chosen.
        let theme = Theme::new(false, Some(rgb(0x8a2be2)));
        assert_eq!(theme.action, rgb(0x8a2be2));
        assert_eq!(theme.on_action, rgb(0xffffff));
        // White on yellow would be a strain.
        let theme = Theme::new(false, Some(rgb(0xffc600)));
        assert_eq!(theme.action, rgb(0xffc600));
        assert_eq!(theme.on_action, rgb(0x1f1126));
    }
}
