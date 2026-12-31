//! Where a page of the system settings belongs. Its title alone does not tell: "Bluetooth" is also the name of a page about privacy.

use super::ax::Element;

pub const APP: &str = "com.apple.systempreferences";

/// How deep the list lies in the window, with some room.
const DEEP: usize = 7;

/// The way down, such as "System Settings > Privacy & Security > Bluetooth", or only the title if the list at the side does not
/// tell it. In English, whatever language the computer speaks, because the rules know the English names.
pub fn way_down(window: &Element, title: &str) -> String {
    let selected = list(window, DEEP).and_then(|it| it.many("AXSelectedRows").into_iter().next());
    let Some((name, category)) = selected.and_then(|row| category(&row, DEEP)) else {
        return title.into();
    };
    let way = format!("System Settings > {category}");
    if title == name || title.is_empty() {
        way
    } else {
        format!("{way} > {title}")
    }
}

/// The first one, because what stands on the page itself comes after it.
fn list(inside: &Element, deep: usize) -> Option<Element> {
    let children = inside.many("AXChildren");
    let is_list = |it: &&Element| it.text("AXRole").as_deref() == Some("AXOutline");
    let found = children.iter().find(is_list).cloned();
    let deeper = deep.checked_sub(1)?;
    found.or_else(|| children.iter().find_map(|it| list(it, deeper)))
}

/// What the row says, and the English name of its page.
fn category(row: &Element, deep: usize) -> Option<(String, &'static str)> {
    let known = row.text("AXIdentifier").and_then(|it| english(&it));
    if let Some(name) = known {
        return Some((row.text("AXValue").unwrap_or_default(), name));
    }
    let deeper = deep.checked_sub(1)?;
    let mut children = row.many("AXChildren").into_iter();
    children.find_map(|it| category(&it, deeper))
}

/// macOS marks each row with the part of the system that shows its page. The end of the mark differs between versions.
fn english(mark: &str) -> Option<&'static str> {
    const PAGES: [(&str, &str); 30] = [
        ("com.apple.settings.PrivacySecurity", "Privacy & Security"),
        ("com.apple.wifi-settings", "Wi-Fi"),
        ("com.apple.BluetoothSettings", "Bluetooth"),
        ("com.apple.Network-Settings", "Network"),
        ("com.apple.Battery-Settings", "Battery"),
        ("com.apple.systempreferences.GeneralSettings", "General"),
        ("com.apple.Accessibility-Settings", "Accessibility"),
        ("com.apple.Appearance-Settings", "Appearance"),
        ("com.apple.ControlCenter-Settings", "Control Center"),
        ("com.apple.Desktop-Settings", "Desktop & Dock"),
        ("com.apple.Displays-Settings", "Displays"),
        ("com.apple.Siri-Settings", "Siri"),
        ("com.apple.Spotlight-Settings", "Spotlight"),
        ("com.apple.Wallpaper-Settings", "Wallpaper"),
        ("com.apple.Notifications-Settings", "Notifications"),
        ("com.apple.Sound-Settings", "Sound"),
        ("com.apple.Focus-Settings", "Focus"),
        ("com.apple.Screen-Time-Settings", "Screen Time"),
        ("com.apple.Lock-Screen-Settings", "Lock Screen"),
        ("com.apple.Touch-ID-Settings", "Touch ID & Password"),
        ("com.apple.Users-Groups-Settings", "Users & Groups"),
        ("com.apple.Internet-Accounts-Settings", "Internet Accounts"),
        ("com.apple.WalletSettings", "Wallet & Apple Pay"),
        (
            "com.apple.systempreferences.AppleIDSettings",
            "Apple Account",
        ),
        ("com.apple.Keyboard-Settings", "Keyboard"),
        ("com.apple.Mouse-Settings", "Mouse"),
        ("com.apple.Trackpad-Settings", "Trackpad"),
        ("com.apple.Print-Scan-Settings", "Printers & Scanners"),
        ("com.apple.Game-Controller-Settings", "Game Controllers"),
        ("com.apple.HeadphoneSettings", "Headphones"),
    ];
    let page = PAGES.iter().find(|(start, _)| mark.starts_with(start));
    page.map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::super::ax::Value;
    use super::super::fake::{self, Fake};
    use super::*;

    const SIDE: &str = "
        AXGroup
          AXSplitGroup
            AXGroup
              AXScrollArea
                AXOutline
                  AXRow
                    AXCell
                      AXStaticText =Bluetooth
                  AXRow
                    AXCell
                      AXStaticText =Privacy & Security
            AXGroup
              AXButton Accessibility";

    /// The settings, with a row selected that has this text and identifier.
    fn settings(title: &str, row: &str, identifier: &str) -> (Fake, Element) {
        let fake = Fake::new();
        let window = fake::window(title);
        let all = fake::draw(&window, SIDE);
        let (list, selected, text) = (&all[4], &all[5], &all[7]);
        fake::set(list, "AXSelectedRows", Value::Many(vec![selected.clone()]));
        fake::set(text, "AXValue", fake::text(row));
        fake::set(text, "AXIdentifier", fake::text(identifier));
        (fake, window)
    }

    #[test]
    fn the_list_at_the_side_tells_where_a_page_belongs() {
        const PRIVACY: &str = "com.apple.settings.PrivacySecurity.extension";
        for (title, row, identifier, way) in [
            (
                "Bluetooth",
                "Bluetooth",
                "com.apple.BluetoothSettings",
                "System Settings > Bluetooth",
            ),
            (
                "Bluetooth",
                "Privacy & Security",
                PRIVACY,
                "System Settings > Privacy & Security > Bluetooth",
            ),
            (
                "Privacy & Security",
                "Privacy & Security",
                PRIVACY,
                "System Settings > Privacy & Security",
            ),
            (
                "Mail",
                "Notifications",
                "com.apple.Notifications-Settings.extension",
                "System Settings > Notifications > Mail",
            ),
            (
                "Battery",
                "Battery",
                "com.apple.Battery-Settings.extension*BatteryPreferences",
                "System Settings > Battery",
            ),
            // In every language.
            (
                "Ton",
                "Ton",
                "com.apple.Sound-Settings.extension",
                "System Settings > Sound",
            ),
            (
                "Bluetooth",
                "Datenschutz & Sicherheit",
                PRIVACY,
                "System Settings > Privacy & Security > Bluetooth",
            ),
            // A name with the sign in it cannot pretend to stand elsewhere.
            (
                "Mail > Bluetooth",
                "Privacy & Security",
                PRIVACY,
                "System Settings > Privacy & Security > Mail > Bluetooth",
            ),
            // Not known, or not told.
            (
                "Focus",
                "Focus",
                "com.apple.Something-New.extension",
                "Focus",
            ),
            ("Bluetooth", "Bluetooth", "", "Bluetooth"),
        ] {
            let (_fake, window) = settings(title, row, identifier);
            assert_eq!(way_down(&window, title), way, "{identifier}");
        }
    }

    #[test]
    fn without_a_list_or_a_selected_row_only_the_title_counts() {
        let _fake = Fake::new();
        let window = fake::window("Bluetooth");
        assert_eq!(way_down(&window, "Bluetooth"), "Bluetooth");
        fake::draw(&window, SIDE);
        assert_eq!(way_down(&window, "Bluetooth"), "Bluetooth");
    }
}
